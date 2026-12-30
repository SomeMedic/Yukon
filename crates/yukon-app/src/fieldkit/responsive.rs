use std::collections::{HashMap, hash_map::RandomState};
use std::hash::BuildHasher;
use std::time::Duration;

use futures::channel::oneshot;

use futures::future::{Either, select, try_join_all};
use uuid::Uuid;
use yukon_state::tabs::Tab;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::fieldkit::Preview;
use yukon_ui::i18n::t;
use yukon_webkit::responsive as web;

use super::{Origin, Panel, Row, Tool, marker, valid};
use crate::coordinator::AppCoordinator;

#[cfg(test)]
mod tests;

const PAGE: usize = 6;
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(super) struct State {
    tokens: RandomState,
    active: HashMap<WindowId, Active>,
}

struct Active {
    origin: Origin,
    source: Source,
    id: Uuid,
    _cancel_on_drop: oneshot::Sender<()>,
}

impl Active {
    fn current(&self, browser: &BrowserState) -> bool {
        valid(browser, &self.origin)
            && browser
                .tab(self.source.tab.as_str())
                .is_some_and(|tab| Source::of(tab, &self.origin).as_ref() == Some(&self.source))
    }
}

pub(super) fn observe(app: &AppCoordinator, browser: &BrowserState) {
    app.fieldkit
        .responsive
        .lock()
        .active
        .retain(|_, job| job.current(browser));
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.active.retain(|_, job| !remove(&job.origin.profile));
}

struct Lease<'a> {
    app: &'a AppCoordinator,
    window: &'a WindowId,
    id: Uuid,
}

impl<'a> Lease<'a> {
    fn start(
        app: &'a AppCoordinator,
        origin: &'a Origin,
        source: &Source,
    ) -> (Self, oneshot::Receiver<()>) {
        let id = Uuid::new_v4();
        let (sender, receiver) = oneshot::channel();
        app.fieldkit.responsive.lock().active.insert(
            origin.window.clone(),
            Active {
                origin: origin.clone(),
                source: source.clone(),
                id,
                _cancel_on_drop: sender,
            },
        );
        (
            Self {
                app,
                window: &origin.window,
                id,
            },
            receiver,
        )
    }

    fn current(&self) -> bool {
        let browser = self.app.shown_state();
        self.app
            .fieldkit
            .responsive
            .lock()
            .active
            .get(self.window)
            .is_some_and(|job| job.id == self.id && job.current(&browser))
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let mut state = self.app.fieldkit.responsive.lock();
        if state
            .active
            .get(self.window)
            .is_some_and(|job| job.id == self.id)
        {
            state.active.remove(self.window);
        }
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct Source {
    tab: TabId,
    address: String,
    generation: u64,
    navigation: u64,
}

fn public_part(part: &str) -> bool {
    let lower = part.to_ascii_lowercase();
    let reserved = [
        "accounts",
        "account",
        "admin",
        "auth",
        "authorize",
        "callback",
        "connect",
        "invite",
        "login",
        "logout",
        "private",
        "register",
        "reset",
        "signin",
        "sign-in",
        "signout",
        "sign-out",
        "signup",
        "sign-up",
        "sso",
        "verify",
        "password",
        "token",
        "session",
        "secret",
        "oauth",
        "credential",
        "saml",
        "otp",
        "apikey",
        "api_key",
    ];
    let opaque = lower.len() >= 24
        && (lower.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
            || lower
                .split(['.', '-', '_'])
                .any(|s| s.len() >= 24 && s.bytes().any(|b| b.is_ascii_digit())));
    !opaque
        && !part.contains(['%', '@', '=', ';', '?', '#', '\\', '/', ':', '&'])
        && !part.chars().any(char::is_control)
        && !reserved.iter().any(|secret| lower.contains(secret))
}

fn public_page(raw: &str) -> bool {
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    raw == url.as_str()
        && url.query().is_none()
        && url.fragment().is_none()
        && !yukon_webkit::restricted_port::is_restricted_port(raw)
        && url
            .host_str()
            .is_some_and(|host| host == "[::1]" || host.split('.').all(public_part))
        && url.path_segments().is_some_and(|mut parts| {
            parts.all(|value| {
                let encoded = format!("p={value}");
                url::form_urlencoded::parse(encoded.as_bytes())
                    .all(|(_, decoded)| public_part(&decoded))
            })
        })
}

impl Source {
    fn of(tab: &Tab, origin: &Origin) -> Option<Self> {
        (tab.window_id == origin.window
            && tab.id != origin.tab
            && tab.live.account.is_none()
            && tab.live.prompts.is_empty()
            && marker::readable(tab, &origin.profile)
            && public_page(&tab.url))
        .then(|| Self {
            tab: tab.id.clone(),
            address: tab.url.clone(),
            generation: tab.profile_generation,
            navigation: tab.page.nav_seq,
        })
    }

    fn token(&self, keys: &RandomState, origin: &Origin, kind: &str) -> u64 {
        keys.hash_one((&origin.window, &origin.profile, &origin.tab, self, kind))
    }

    fn host(&self) -> String {
        url::Url::parse(&self.address)
            .map(|url| url.origin().ascii_serialization())
            .unwrap_or_default()
    }

    fn action(&self, keys: &RandomState, origin: &Origin, kind: &str) -> String {
        format!("{kind}:{}", self.token(keys, origin, kind))
    }
}

fn menu(state: &BrowserState, origin: &Origin, keys: &RandomState, page: usize) -> Panel {
    let mut panel = Panel::new(t(
        "Choose a public page. Private tabs, sign-in links and URLs with parameters are excluded.",
    ));
    let mut tabs = state.view_tabs(origin.window.as_str(), Some(&origin.profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let pages: Vec<_> = tabs
        .into_iter()
        .filter_map(|tab| Source::of(tab, origin))
        .collect();
    if pages.is_empty() {
        panel.rows.push(
            Row::new(t("Open a public page in this window, then try again."), "")
                .button(t("Refresh"), ""),
        );
        return panel;
    }
    let page = page.min(pages.len().saturating_sub(1) / PAGE);
    let mut header = Row::new(t("Open tabs"), pages.len().to_string()).section();
    if page > 0 {
        header = header.button(t("Previous"), format!("pages:{}", page - 1));
    }
    if page + 1 < pages.len().div_ceil(PAGE) {
        header = header.button(t("Next"), format!("pages:{}", page + 1));
    }
    panel.rows.push(header);
    for source in pages.iter().skip(page * PAGE).take(PAGE) {
        panel.rows.push(
            Row::new(
                source.host(),
                source.address.chars().take(128).collect::<String>(),
            )
            .button(t("Select page"), source.action(keys, origin, "choose")),
        );
    }
    panel
}

fn confirm(source: &Source, keys: &RandomState, origin: &Origin) -> Panel {
    let mut panel = Panel::new(t(
        "WebKit will load this page three times in separate temporary sessions.",
    ));
    panel
        .rows
        .push(Row::new(source.host(), source.address.clone()));
    panel.rows.push(Row::new(
        t("No profile cookies or sign-in data"),
        t("Scripts and embedded frames are off. Some pages may look incomplete."),
    ));
    panel.rows.push(Row::new(
        t("The page can load images, styles and fonts"),
        t("Third-party resources may receive this page's address."),
    ));
    panel.rows.push(
        Row::new(
            t("Phone, tablet and desktop"),
            "390 × 844   ·   768 × 1024   ·   1440 × 900",
        )
        .button(t("Load previews"), source.action(keys, origin, "portrait"))
        .button(t("Back"), ""),
    );
    panel
}

fn sizes(rotated: bool) -> [(&'static str, u32, u32); 3] {
    let mut views = [
        (t("Phone"), 390, 844),
        (t("Tablet"), 768, 1024),
        (t("Desktop"), 1440, 900),
    ];
    if rotated {
        for (_, width, height) in &mut views[..2] {
            std::mem::swap(width, height);
        }
    }
    views
}

fn controls(source: &Source, keys: &RandomState, origin: &Origin, rotated: bool) -> Row {
    let (refresh, rotate) = if rotated {
        ("landscape", "portrait")
    } else {
        ("portrait", "landscape")
    };
    Row::new(source.host(), t("Each update loads the page three times."))
        .button(t("Refresh"), source.action(keys, origin, refresh))
        .button(t("Rotate"), source.action(keys, origin, rotate))
        .button(t("Other page"), "")
}

fn stale() -> Panel {
    let mut panel = Panel::new(t("The page changed. Go back and select it again."));
    panel
        .rows
        .push(Row::new(t("Open tabs"), "").button(t("Back"), ""));
    panel
}

async fn render(app: &AppCoordinator, source: &Source, rotated: bool) -> Option<Vec<Preview>> {
    let views = sizes(rotated);
    let pictures = try_join_all(views.into_iter().map(|(_, width, height)| async move {
        web::snapshot(&source.address, width, height)
            .await
            .ok_or(())
    }))
    .await
    .ok()?;
    crate::counted::prepare_in_background(
        app.background_executor.get(),
        "responsive-preview",
        move || {
            pictures
                .into_iter()
                .zip(views)
                .map(|(picture, (title, width, height))| {
                    Some(Preview {
                        title: title.to_owned(),
                        detail: format!("{width} × {height}"),
                        width,
                        height,
                        bgra: picture.bgra()?.into(),
                    })
                })
                .collect()
        },
    )
    .await
    .ok()?
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    if !web::AVAILABLE || !app.offers_webkit() {
        return Panel::new(t("Responsive View requires WebKit on macOS."));
    }
    let state = app.shown_state();
    let Some(tab) = state.active_tab(window.as_str()) else {
        return stale();
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !valid(&state, &origin) {
        return stale();
    }
    let keys = app.fieldkit.responsive.lock().tokens.clone();
    let Some((kind, id)) = action.split_once(':') else {
        return menu(&state, &origin, &keys, 0);
    };
    if kind == "pages" {
        return menu(&state, &origin, &keys, id.parse().unwrap_or_default());
    }
    let Ok(id) = id.parse::<u64>() else {
        return stale();
    };
    let Some(source) = state
        .view_tabs(window.as_str(), Some(profile))
        .into_iter()
        .filter_map(|tab| Source::of(tab, &origin))
        .find(|source| source.token(&keys, &origin, kind) == id)
    else {
        return stale();
    };
    let rotated = match kind {
        "choose" => return confirm(&source, &keys, &origin),
        "portrait" => false,
        "landscape" => true,
        _ => return stale(),
    };
    let Some(executor) = app.background_executor.get() else {
        return stale();
    };
    let (lease, cancel) = Lease::start(app, &origin, &source);
    if !lease.current() {
        return stale();
    }
    let mut panel = Panel::new(t("WebKit · Three isolated sessions · JavaScript off"));
    let timeout = std::pin::pin!(executor.timer(TIMEOUT));
    let cancel_or_timeout = select(cancel, timeout);
    let task = render(app, &source, rotated);
    match select(std::pin::pin!(task), cancel_or_timeout).await {
        Either::Left((Some(previews), _)) => panel.previews = previews,
        Either::Left((None, _)) => {
            panel.message = t("Could not preview this page. Redirects, downloads and sign-in requests are blocked.").to_owned();
        }
        Either::Right((Either::Left(_), _)) => return stale(),
        Either::Right((Either::Right(_), _)) => {
            panel.message =
                t("The preview timed out. The temporary sessions were closed.").to_owned();
        }
    }
    if !lease.current() {
        return stale();
    }
    panel.rows.push(controls(&source, &keys, &origin, rotated));
    panel
}
