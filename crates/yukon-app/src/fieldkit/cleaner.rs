use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use yukon_state::omnibox::url::{LinkCleanup, clean_url_report};
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::{t, tf};

use super::{Origin, Panel, Row, Tool, safe_url, valid};
use crate::coordinator::AppCoordinator;

#[cfg(test)]
mod tests;

const PAGE: usize = 6;

#[derive(Default)]
pub(super) struct State {
    tokens: RandomState,
}

pub(super) fn clear(state: &mut State, _remove: impl Fn(&ProfileId) -> bool) {
    *state = State::default();
}

fn eligible(tab: &Tab, origin: &Origin) -> bool {
    tab.window_id == origin.window
        && tab.profile_id == origin.profile
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.live.account.is_none()
        && tab.page.has_page()
        && tab.live.security != SecurityState::Dangerous
        && safe_url(&tab.url)
}

fn domain(tab: &Tab) -> String {
    url::Url::parse(&tab.url)
        .map(|url| url[url::Position::BeforeHost..url::Position::AfterPort].to_owned())
        .unwrap_or_default()
}

fn info(report: &LinkCleanup) -> &'static str {
    if report.signed {
        t("Signed link. All parameters will be kept.")
    } else if report.removed == 0 {
        t("No known tracking tags.")
    } else {
        t("Tracking tags are removed when you copy a link.")
    }
}

fn link_panel(tab: &Tab, token: u64, report: &LinkCleanup, message: Option<&str>) -> Panel {
    let mut panel = Panel::new(message.unwrap_or_else(|| info(report)));
    panel.rows.push(
        Row::new(
            domain(tab),
            t("Parameter values and fragments stay hidden."),
        )
        .button(t("Open tabs"), "tabs:0"),
    );
    if report.removed > 0 {
        panel.rows.push(
            Row::new(t("Removed tags"), report.tags.join(" · "))
                .button(t("Copy clean link"), format!("copy:{token}")),
        );
    }
    let detail = if report.removed > 0 {
        t("Keep all parameters, including tracking tags.")
    } else if message.is_some() {
        info(report)
    } else {
        ""
    };
    panel.rows.push(
        Row::new(t("Original link"), detail)
            .button(t("Copy original"), format!("original:{token}")),
    );
    panel
}

fn changed() -> Panel {
    let mut panel = Panel::new(t("The link changed. Choose a tab again."));
    panel
        .rows
        .push(Row::new(t("Open tabs"), "").button(t("Back"), "tabs:0"));
    panel
}

fn list(sources: &[(usize, &Tab, u64)], page: usize) -> Panel {
    if sources.is_empty() {
        return Panel::new(t("Open a website in this window to clean a link."));
    }
    let mut panel = Panel::new(t("Choose a tab to check its link."));
    let mut head = Row::new(t("Open tabs"), sources.len().to_string()).section();
    let page = page.min(sources.len().saturating_sub(1) / PAGE);
    if page > 0 {
        head = head.button(t("Previous"), format!("tabs:{}", page - 1));
    }
    if page + 1 < sources.len().div_ceil(PAGE) {
        head = head.button(t("Next"), format!("tabs:{}", page + 1));
    }
    panel.rows.push(head);
    for (index, tab, token) in sources.iter().skip(page * PAGE).take(PAGE) {
        panel.rows.push(
            Row::new(
                domain(tab),
                tf("Tab {number}", &[("number", &index.to_string())]),
            )
            .button(t("Check link"), format!("preview:{token}")),
        );
    }
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let state = app.shown_state();
    let Some(active) = state.active_tab(window.as_str()) else {
        return changed();
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: active.id.clone(),
    };
    if !valid(&state, &origin) || state.focus_order.first() != Some(window) {
        return changed();
    }
    let Some(owner) = state.profile(profile.as_str()) else {
        return changed();
    };
    let tokens = app.fieldkit.cleaner.lock().tokens.clone();
    let context = tokens.hash_one((
        window,
        profile,
        owner.created_at,
        &active.id,
        active.profile_generation,
        active.page.nav_seq,
        &active.url,
    ));
    let token = |tab: &Tab| {
        tokens.hash_one((
            context,
            &tab.id,
            tab.profile_generation,
            tab.page.nav_seq,
            &tab.url,
        ))
    };
    if action.is_empty() && eligible(active, &origin) {
        return link_panel(active, token(active), &clean_url_report(&active.url), None);
    }
    let tabs = state.view_tabs(window.as_str(), Some(profile));
    if action.is_empty() || action.starts_with("tabs:") {
        let page = match action.strip_prefix("tabs:").unwrap_or("0").parse() {
            Ok(page) => page,
            Err(_) => return changed(),
        };
        let mut sources: Vec<_> = tabs
            .into_iter()
            .enumerate()
            .filter(|(_, tab)| eligible(tab, &origin))
            .map(|(index, tab)| (index + 1, tab.as_ref(), token(tab)))
            .collect();
        sources.sort_by_key(|(_, tab, _)| std::cmp::Reverse(tab.last_active_at));
        return list(&sources, page);
    }
    let Some((command, value)) = action.split_once(':') else {
        return changed();
    };
    let Ok(value) = value.parse::<u64>() else {
        return changed();
    };
    let Some(tab) = tabs
        .into_iter()
        .find(|tab| eligible(tab, &origin) && token(tab) == value)
    else {
        return changed();
    };
    let report = clean_url_report(&tab.url);
    let message = match command {
        "preview" => None,
        "copy" if report.removed > 0 => {
            app.copy_text(report.url.clone());
            Some(t("Copied a clean link without trackers"))
        }
        "original" => {
            app.copy_text(tab.url.clone());
            Some(t("Original link copied."))
        }
        _ => return changed(),
    };
    link_panel(tab, value, &report, message)
}
