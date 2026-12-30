use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::time::{Duration, Instant};

use futures::channel::oneshot;
use serde_json::Value;
use yukon_state::model::PageEngine;
use yukon_state::tabs::SecurityState;
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::{t, tf};
use yukon_ui::{Confirmation, HostCommand, UiHost as _};

use super::{Panel, Request, Row, safe_url};
use crate::coordinator::AppCoordinator;
use crate::webkit::site_data::resolve_domains_with_engine;
use crate::webkit::{page, services};

#[cfg(test)]
mod tests;

const LIFETIME: Duration = Duration::from_secs(120);

struct Permit {
    action: String,
    stamp: u64,
    issued: Instant,
}

#[derive(Default)]
pub(super) struct State {
    keys: RandomState,
    pending: HashMap<WindowId, Permit>,
}

pub(super) fn clear(state: &mut State, _remove: impl Fn(&ProfileId) -> bool) {
    *state = State::default();
}

impl State {
    fn issue(&mut self, window: &WindowId, stamp: u64, kind: &str) -> String {
        self.pending.retain(|_, p| p.issued.elapsed() < LIFETIME);
        let action = format!("{kind}:{}", uuid::Uuid::new_v4());
        self.pending.insert(
            window.clone(),
            Permit {
                action: action.clone(),
                stamp,
                issued: Instant::now(),
            },
        );
        action
    }

    fn take(&mut self, window: &WindowId, stamp: u64, action: &str) -> bool {
        if self.pending.get(window).is_none_or(|p| p.action != action) {
            return false;
        }
        self.pending
            .remove(window)
            .is_some_and(|p| p.stamp == stamp && p.issued.elapsed() < LIFETIME)
    }
}

struct Target {
    origin: String,
    host: String,
    container: Option<String>,
    dir: String,
    carry: String,
    stamp: u64,
}

fn target(app: &AppCoordinator, request: &Request) -> Option<Target> {
    let source = &request.origin;
    let state = app.shown_state();
    let tab = state.tab(source.tab.as_str())?;
    if !app.accepts_tool(request)
        || state.focus_order.first() != Some(&source.window)
        || tab.window_id != source.window
        || tab.live.loading
        || tab.live.discarded
        || tab.live.navigation.is_some()
        || tab.live.security == SecurityState::Dangerous
        || tab.live.account.is_some()
        || !tab.page.has_page()
        || !safe_url(&tab.url)
    {
        return None;
    }
    let url = url::Url::parse(&tab.url).ok()?;
    let host = url.host_str()?.to_owned();
    if host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    let profile = state.profile(source.profile.as_str())?;
    let carry = state.engine_profile(&source.profile);
    if carry.contains('@')
        || state
            .profiles
            .values()
            .any(|other| other.id != profile.id && other.engine_profile() == carry)
    {
        return None;
    }
    let container = match &tab.container_id {
        Some(id) if id.is_usable() && profile.container(id).is_some() => Some(id.to_string()),
        Some(_) => return None,
        None => None,
    };
    let engine = app.engine()?;
    let owner = app.engine_profile(&source.profile)?;
    let identity = engine.profile_info(owner).ok()?;
    if identity.destroyed || identity.off_the_record {
        return None;
    }
    let committed = match app.page_engine_of(&state, &tab.id) {
        PageEngine::Chromium => {
            let id = app.engine_tab(&tab.id)?;
            let info = engine.tab_info(id).ok()?;
            let bridge = app.bridge.lock();
            let binding = bridge.tab_bindings.get(&tab.id)?;
            if info.profile != Some(owner)
                || info.closed
                || info.discarded
                || info.frozen
                || info.loading
                || info.url != tab.url
                || info.committed_url != tab.url
                || binding.window != tab.window_id
                || binding.container != tab.container_id
                || binding.engine_profile() != Some(owner)
            {
                return None;
            }
            (Some((id, info.committed_document_count)), None)
        }
        PageEngine::Webkit => {
            if container.is_some()
                || page::profile_of(&tab.id)? != carry
                || services::page_url(&tab.id)? != tab.url
                || services::page_loading(&tab.id)
            {
                return None;
            }
            (None, Some(page::generation(&tab.id)?))
        }
    };
    let dir = app.service_profile_dir(&source.profile)?;
    let keys = app.fieldkit.reset.lock().keys.clone();
    let bridge = app.bridge.lock();
    let stamp = keys.hash_one((
        (
            &tab.id,
            &tab.window_id,
            &tab.profile_id,
            &tab.url,
            tab.page.nav_seq,
        ),
        (
            state.window(source.window.as_str())?.created_at,
            profile.created_at,
            tab.created_at,
            tab.last_active_at,
            tab.profile_generation,
            request.generation,
        ),
        (
            bridge.readers.document(&tab.id),
            bridge.profile_generation(&source.profile),
        ),
        (&dir, &carry, &container, owner, committed),
    ));
    Some(Target {
        origin,
        host,
        container,
        dir,
        carry,
        stamp,
    })
}

fn valid_site(host: &str, site: &str) -> bool {
    !site.is_empty()
        && (site == host
            || (site.contains('.')
                && host.ends_with(&format!(".{site}"))
                && host.parse::<std::net::IpAddr>().is_err()))
}

fn review(message: &str) -> Panel {
    let mut panel = Panel::new(message);
    panel
        .rows
        .push(Row::new(t("Current tab"), "").button(t("Review site data"), "review"));
    panel
}

fn stale() -> Panel {
    review(t(
        "The site changed or the confirmation expired. Review the site again.",
    ))
}

fn scope(container: bool) -> &'static str {
    if container {
        t("Cookies, site storage and cache in this tab’s container only.")
    } else {
        t(
            "Site storage and cookies, including embedded cookies and WebKit data, in this profile only. Containers are excluded.",
        )
    }
}

fn extent(site: &str) -> String {
    if site.starts_with('[') || site.parse::<std::net::IpAddr>().is_ok() {
        return tf(
            "{site} across HTTP, HTTPS and all ports.",
            &[("site", site)],
        );
    }
    tf(
        "{site} and all its subdomains, across HTTP, HTTPS and all ports.",
        &[("site", site)],
    )
}

fn warning() -> &'static str {
    t("You may be signed out and lose offline data. This can’t be undone.")
}

fn scope_panel(page: &Target, site: &str, action: String) -> Panel {
    let mut panel = Panel::new(t("Check which site and storage will be reset."));
    panel.rows.push(Row::new(t("Current tab"), &page.origin));
    panel.rows.push(Row::new(t("Site to reset"), extent(site)));
    panel.rows.push(Row::new(
        t("Will be cleared"),
        scope(page.container.is_some()),
    ));
    panel.rows.push(Row::new(
        t("Will be kept"),
        t("Other sites, bookmarks, history, saved passwords and permissions."),
    ));
    panel
        .rows
        .push(Row::new(t("Before you reset"), warning()).button(t("Reset site…"), action));
    panel
}

fn outcome(site: &str, container: bool, result: Option<&Value>) -> Panel {
    let cookies = result
        .and_then(|v| v.get("cookies"))
        .and_then(Value::as_u64);
    let storage = result
        .and_then(|v| v.get("storage"))
        .and_then(Value::as_bool);
    let message = if storage == Some(true) && (container || cookies.is_some()) {
        t("Site data cleared.")
    } else if result.is_some() {
        t("The reset was incomplete. Some site data may remain.")
    } else {
        t("Could not verify the reset. Some data may already have been removed.")
    };
    let mut panel = Panel::new(message);
    let detail = cookies.map_or_else(
        || scope(container).to_owned(),
        |count| tf("Cookies removed: {count}", &[("count", &count.to_string())]),
    );
    panel.rows.push(Row::new(site, detail));
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    request: &Request,
    sender: &oneshot::Sender<Panel>,
) -> Panel {
    let window = &request.origin.window;
    let action = request.action.as_str();
    if matches!(action, "" | "review") {
        app.fieldkit.reset.lock().pending.remove(window);
    }
    let Some(page) = target(app, request) else {
        app.fieldkit.reset.lock().pending.remove(window);
        return review(t(
            "Open a loaded website in a regular, unshared profile to reset its data.",
        ));
    };
    if action.starts_with("reload:") {
        if !sender.is_canceled() && app.fieldkit.reset.lock().take(window, page.stamp, action) {
            app.send(HostCommand::Reload(request.origin.tab.clone(), false));
            return Panel {
                dismiss: true,
                ..Default::default()
            };
        }
        return stale();
    }
    let Some(engine) = app.engine() else {
        return stale();
    };
    let Some(site) = resolve_domains_with_engine(engine.clone(), vec![page.host.clone()])
        .await
        .remove(&page.host)
        .filter(|site| valid_site(&page.host, site))
    else {
        return review(t(
            "Yukon couldn’t verify the site boundary. No data was cleared.",
        ));
    };
    let current =
        || !sender.is_canceled() && target(app, request).is_some_and(|p| p.stamp == page.stamp);
    if !current() {
        return stale();
    }
    let stamp = app.fieldkit.reset.lock().keys.hash_one((page.stamp, &site));
    if matches!(action, "" | "review") {
        let permit = app.fieldkit.reset.lock().issue(window, stamp, "reset");
        return scope_panel(&page, &site, permit);
    }
    if !action.starts_with("reset:") || !app.fieldkit.reset.lock().take(window, stamp, action) {
        return stale();
    }
    let container = page.container.is_some();
    let question = Confirmation {
        title: tf("Reset site data for {site}?", &[("site", &site)]),
        message: format!("{}\n{}\n\n{}", extent(&site), scope(container), warning()),
        confirm: t("Reset site").to_owned(),
        destructive: true,
    };
    let confirmation = app.fieldkit.reset.lock().issue(window, stamp, "confirm");
    let confirmed = app.ask_in_window(window, question).await.unwrap_or(false);
    let valid = app.fieldkit.reset.lock().take(window, stamp, &confirmation);
    if !confirmed {
        return review(t("Reset cancelled. No data was cleared."));
    }
    if !valid || !current() {
        return stale();
    }
    let result = app
        .clear_site_of(
            engine,
            &request.origin.profile,
            page.container.as_deref(),
            page.dir,
            page.carry,
            &page.origin,
        )
        .await;
    let mut panel = outcome(&site, container, result.as_ref());
    if current() {
        let mut state = app.fieldkit.reset.lock();
        if !state.pending.contains_key(window) {
            let reload = state.issue(window, page.stamp, "reload");
            panel.rows.push(
                Row::new(
                    t("Current tab"),
                    t("Open tabs can recreate site data. Reload to see changes."),
                )
                .button(t("Reload"), reload)
                .button(t("Review site data"), "review"),
            );
        }
    }
    panel
}
