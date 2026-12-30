use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

use yukon_engine::EngineTabId;
use yukon_state::model::PageEngine;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, environments::allowed_path, safe_url, shot, valid};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};
use model::Snapshot;
use panel::List;

pub(super) mod model;
mod panel;
#[cfg(test)]
mod tests;

const SCRIPT: &str = include_str!("requests/page.js");
const WORLD: PageWorld = PageWorld {
    name: "Yukon Resource Inventory",
    deadline: Duration::from_secs(2),
};
const PAGE: usize = 8;

#[derive(Default)]
pub(super) struct State {
    tokens: RandomState,
}

pub(super) fn clear(state: &mut State, _remove: impl Fn(&ProfileId) -> bool) {
    *state = State::default();
}

fn stale() -> &'static str {
    t("The page or resource changed. Refresh the list.")
}

struct Page {
    tab: TabId,
    engine: EngineTabId,
    site: String,
    path: String,
    token: u64,
}

impl Page {
    fn new(
        app: &AppCoordinator,
        state: &BrowserState,
        origin: &Origin,
        tab: &Tab,
        keys: &RandomState,
    ) -> Option<Self> {
        if tab.window_id != origin.window
            || tab.profile_id != origin.profile
            || tab.is_incognito()
            || tab.live.loading
            || tab.live.discarded
            || tab.live.peek
            || tab.live.account.is_some()
            || tab.live.security == SecurityState::Dangerous
            || !tab.page.has_page()
            || !safe_url(&tab.url)
            || yukon_state::engines::page_engine_of(state, tab) != PageEngine::Chromium
        {
            return None;
        }
        let url = url::Url::parse(&tab.url).ok()?;
        let path = if allowed_path(url.path()) {
            url.path().chars().take(80).collect()
        } else {
            t("Private path").to_owned()
        };
        let engine = app.engine_tab(&tab.id)?;
        let caller = state.tab(origin.tab.as_str())?;
        let documents = {
            let bridge = app.bridge.lock();
            (
                bridge.readers.document(&caller.id),
                bridge.readers.document(&tab.id),
            )
        };
        let token = keys.hash_one((
            (&caller.id, caller.page.nav_seq, caller.profile_generation),
            &tab.id,
            &tab.window_id,
            &tab.profile_id,
            state.profile(tab.profile_id.as_str())?.created_at,
            tab.profile_generation,
            &tab.url,
            tab.page.nav_seq,
            engine,
            documents,
            app.fieldkit.generation(),
        ));
        Some(Self {
            tab: tab.id.clone(),
            engine,
            site: url.origin().ascii_serialization(),
            path,
            token,
        })
    }

    fn current(&self, app: &AppCoordinator, origin: &Origin, keys: &RandomState) -> bool {
        let state = app.shown_state();
        valid(&state, origin)
            && state.focus_order.first() == Some(&origin.window)
            && state.tab(self.tab.as_str()).is_some_and(|tab| {
                Self::new(app, &state, origin, tab, keys).is_some_and(|p| p.token == self.token)
                    && shot::ready(app, tab)
            })
    }

    async fn read(
        &self,
        app: &AppCoordinator,
        origin: &Origin,
        keys: &RandomState,
        assets: bool,
        preview: Option<usize>,
    ) -> Result<Snapshot, &'static str> {
        if !self.current(app, origin, keys) {
            return Err(stale());
        }
        let args = serde_json::json!({ "origin": self.site, "assets": assets, "preview": preview });
        let script = format!("({SCRIPT})({args})");
        let engine = app.engine().ok_or_else(stale)?;
        let (response, _) =
            evaluate_in_world(engine.as_ref(), self.engine, None, WORLD, &script).await;
        if !self.current(app, origin, keys) {
            return Err(stale());
        }
        response
            .and_then(|v| Snapshot::from_page(v, assets, preview, &self.site))
            .ok_or_else(|| {
                t("Could not read the page. Wait for it to finish loading and try again.")
            })
    }
}

fn tabs(pages: &[Page], index: usize) -> Panel {
    let mut panel = Panel::new(t("Choose a loaded Chromium page in this window."));
    let index = index.min(pages.len().saturating_sub(1) / PAGE);
    let mut heading = Row::new(t("Open tabs"), pages.len().to_string()).section();
    if index > 0 {
        heading = heading.button(t("Previous"), format!("tabs:{}", index - 1));
    }
    if index + 1 < pages.len().div_ceil(PAGE) {
        heading = heading.button(t("Next"), format!("tabs:{}", index + 1));
    }
    panel.rows.push(heading);
    for page in pages.iter().skip(index * PAGE).take(PAGE) {
        panel.rows.push(
            Row::new(&page.site, &page.path)
                .button(t("Inspect"), format!("list:{}:all:0", page.token)),
        );
    }
    if pages.is_empty() {
        panel.rows.push(Row::new(
            t("No eligible pages."),
            t("Private, temporary and sleeping tabs are excluded."),
        ));
    }
    panel
}

async fn inspect(
    app: &AppCoordinator,
    origin: &Origin,
    assets: bool,
    action: &str,
    input: &str,
) -> Result<Panel, &'static str> {
    let keys = if assets {
        app.fieldkit.assets.lock().tokens.clone()
    } else {
        app.fieldkit.requests.lock().tokens.clone()
    };
    let state = app.shown_state();
    let mut candidates = state.view_tabs(origin.window.as_str(), Some(&origin.profile));
    candidates.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let pages: Vec<_> = candidates
        .into_iter()
        .filter_map(|tab| Page::new(app, &state, origin, tab, &keys))
        .collect();
    if let Some(page) = action.strip_prefix("tabs:") {
        return Ok(tabs(&pages, page.parse().map_err(|_| stale())?));
    }
    let list = if action.is_empty() {
        let Some(active) = pages.iter().find(|p| p.tab == origin.tab) else {
            return Ok(tabs(&pages, 0));
        };
        List::new(active.token)
    } else {
        List::parse(action, assets).ok_or_else(stale)?
    };
    let page = pages
        .iter()
        .find(|p| p.token == list.token)
        .ok_or_else(stale)?;
    let snapshot = page
        .read(app, origin, &keys, assets, list.preview(assets))
        .await?;
    if let Some((index, digest, copy)) = list.detail {
        let same = |entry: &&model::Entry| entry.digest(&keys, page.token) == digest;
        let entry = if assets {
            snapshot.rows.get(index).filter(same)
        } else {
            snapshot.rows.iter().find(same)
        }
        .ok_or_else(stale)?;
        if copy {
            let path = entry.address().ok_or_else(stale)?;
            if !page.current(app, origin, &keys) {
                return Err(stale());
            }
            app.copy_text(path.to_owned());
        }
        Ok(list.details(&snapshot, entry, assets, copy, input))
    } else {
        Ok(list.render(&snapshot, page, assets, input, &keys))
    }
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    let state = app.shown_state();
    let Some(tab) = state.active_tab(window.as_str()) else {
        return Panel::new(stale());
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !valid(&state, &origin) || !matches!(tool, Tool::Requests | Tool::Assets) {
        return Panel::new(stale());
    }
    inspect(app, &origin, tool == Tool::Assets, action, input.trim())
        .await
        .unwrap_or_else(|message| {
            let mut panel = Panel::new(message);
            panel.rows.push(
                Row::new(t("Open tabs"), "")
                    .button(t("Refresh"), "")
                    .button(t("Tabs"), "tabs:0"),
            );
            panel
        })
}
