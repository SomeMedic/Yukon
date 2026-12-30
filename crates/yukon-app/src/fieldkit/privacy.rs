use serde::Deserialize;
use yukon_engine::{EngineProfileId, EngineTabId};
use yukon_state::model::PageEngine;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, safe_url, valid};
use crate::coordinator::AppCoordinator;

mod panel;
#[cfg(test)]
mod tests;

const SCRIPT: &str = include_str!("privacy/counts.js");
const MAX_PAGES: usize = 128;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Scope {
    Tab,
    Window,
}

impl Scope {
    fn select(action: &str, home: bool) -> Option<Self> {
        match (action, home) {
            ("" | "tab", false) => Some(Self::Tab),
            ("", true) | ("window", _) => Some(Self::Window),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Tab => "tab",
            Self::Window => "window",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Counts {
    tabs: usize,
    paused: usize,
    total: u64,
    blocked: u64,
    third: u64,
    third_blocked: u64,
    trackers: Option<u64>,
    ads: Option<u64>,
}

impl Counts {
    fn parse(value: serde_json::Value, pages: usize) -> Option<Self> {
        let c: Self = serde_json::from_value(value).ok()?;
        (c.tabs > 0
            && c.tabs <= pages
            && c.paused <= c.tabs
            && c.total < (1 << 53)
            && c.blocked <= c.total
            && c.third <= c.total
            && c.third_blocked <= c.third.min(c.blocked)
            && c.third - c.third_blocked <= c.total - c.blocked
            && c.trackers.is_none_or(|n| n <= c.blocked)
            && c.ads.is_none_or(|n| n <= c.blocked))
        .then_some(c)
    }
}

#[derive(PartialEq, Eq)]
struct Page {
    tab: TabId,
    engine: EngineTabId,
    chrome: i32,
    profile_generation: u64,
    navigation: u64,
    document: u64,
    committed: i32,
}

fn eligible(state: &BrowserState, origin: &Origin, tab: &Tab) -> bool {
    tab.window_id == origin.window
        && tab.profile_id == origin.profile
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.live.account.is_none()
        && tab.live.security != SecurityState::Dangerous
        && tab.page.has_page()
        && safe_url(&tab.url)
        && yukon_state::engines::page_engine_of(state, tab) == PageEngine::Chromium
}

#[derive(PartialEq, Eq)]
struct Snapshot {
    owner: EngineProfileId,
    generation: u64,
    pages: Vec<Page>,
    limited: bool,
}

impl Snapshot {
    fn new(app: &AppCoordinator, origin: &Origin, scope: Scope) -> Option<Self> {
        let state = app.shown_state();
        if !valid(&state, origin) {
            return None;
        }
        let engine = app.engine()?;
        let owner = app.engine_profile(&origin.profile)?;
        let profile = engine.profile_info(owner).ok()?;
        if profile.destroyed || profile.off_the_record {
            return None;
        }
        let tabs = match scope {
            Scope::Tab => vec![state.tab(origin.tab.as_str())?],
            Scope::Window => state.view_tabs(origin.window.as_str(), Some(&origin.profile)),
        };
        let mut pages = Vec::new();
        let mut limited = false;
        for tab in tabs {
            if !eligible(&state, origin, tab) {
                continue;
            }
            if pages.len() == MAX_PAGES {
                limited = true;
                break;
            }
            let Some(id) = app.engine_tab(&tab.id) else {
                continue;
            };
            let Ok(info) = engine.tab_info(id) else {
                continue;
            };
            if info.tab_id <= 0
                || info.profile != Some(owner)
                || info.closed
                || info.discarded
                || info.loading
                || info.url != tab.url
                || (!info.committed_url.is_empty() && info.committed_url != tab.url)
            {
                continue;
            }
            pages.push(Page {
                tab: tab.id.clone(),
                engine: id,
                chrome: info.tab_id,
                profile_generation: tab.profile_generation,
                navigation: tab.page.nav_seq,
                document: app.bridge.lock().readers.document(&tab.id),
                committed: info.committed_document_count,
            });
        }
        Some(Self {
            owner,
            generation: app.fieldkit.generation(),
            pages,
            limited,
        })
    }

    fn expression(&self) -> String {
        let ids = self
            .pages
            .iter()
            .map(|page| page.chrome)
            .collect::<Vec<_>>();
        format!("({SCRIPT})({ids:?})")
    }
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
    let changed = || Panel::new(t("The open pages changed. Reopen the privacy report."));
    let Some(tab) = state.active_tab(window.as_str()) else {
        return changed();
    };
    let home = tab.shows_new_tab();
    let Some(scope) = Scope::select(action, home) else {
        return changed();
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !valid(&state, &origin) {
        return changed();
    }
    drop(state);
    let unavailable = || {
        panel::base(
            scope,
            home,
            t("uBlock statistics are unavailable. Try again later."),
        )
    };
    let Some(snapshot) = Snapshot::new(app, &origin, scope) else {
        return unavailable();
    };
    if snapshot.pages.is_empty() {
        return panel::base(
            scope,
            home,
            t("Open a website in a regular Chromium tab and wait for it to load."),
        );
    }
    let reply = app
        .blocker_call(snapshot.owner, snapshot.expression(), false)
        .await;
    if Snapshot::new(app, &origin, scope).as_ref() != Some(&snapshot) {
        return changed();
    }
    let Some(report) = reply
        .ok()
        .and_then(|value| Counts::parse(value, snapshot.pages.len()))
    else {
        return unavailable();
    };
    panel::report(scope, home, &snapshot, &report)
}
