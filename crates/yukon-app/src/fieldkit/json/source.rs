use std::time::Duration;

use yukon_engine::EngineTabId;
use yukon_state::model::PageEngine;
use yukon_state::tabs::Tab;
use yukon_state::{BrowserState, TabId};
use yukon_ui::i18n::t;

use super::{AppCoordinator, Origin, Panel, Row, changed, marker, tree};
use crate::page_world::{PageWorld, evaluate_in_world};

pub(super) const SCRIPT: &str = include_str!("page.js");
const WORLD: PageWorld = PageWorld {
    name: "Yukon JSON",
    deadline: Duration::from_secs(2),
};
const PAGE: usize = 6;

fn eligible(state: &BrowserState, tab: &Tab, origin: &Origin) -> bool {
    tab.window_id == origin.window
        && tab.live.account.is_none()
        && marker::readable(tab, &origin.profile)
        && yukon_state::engines::page_engine_of(state, tab) == PageEngine::Chromium
}

pub(super) struct Source {
    pub(super) tab: TabId,
    pub(super) stamp: u64,
    pub(super) site: String,
    url: String,
    engine: EngineTabId,
}

impl Source {
    fn from(app: &AppCoordinator, origin: &Origin, tab: &Tab) -> Option<Self> {
        let parsed = url::Url::parse(&tab.url).ok()?;
        Some(Self {
            tab: tab.id.clone(),
            stamp: marker::checked_stamp(app, &tab.id, &origin.profile)?,
            site: tree::excerpt(parsed.host_str()?, 88),
            url: tab.url.clone(),
            engine: app.engine_tab(&tab.id)?,
        })
    }

    pub(super) fn current(app: &AppCoordinator, origin: &Origin, tab: &TabId) -> Option<Self> {
        let state = app.shown_state();
        let tab = state.tab(tab.as_str())?;
        if !eligible(&state, tab, origin) {
            return None;
        }
        Self::from(app, origin, tab)
    }

    pub(super) async fn read(
        &self,
        app: &AppCoordinator,
        origin: &Origin,
    ) -> Result<String, &'static str> {
        let engine = app.engine().ok_or_else(changed)?;
        let script = format!(
            "({SCRIPT})({},{})",
            serde_json::json!(&self.url),
            tree::MAX_BYTES
        );
        let (response, _) =
            evaluate_in_world(engine.as_ref(), self.engine, None, WORLD, &script).await;
        if Self::current(app, origin, &self.tab).map(|s| s.stamp) != Some(self.stamp) {
            return Err(changed());
        }
        match response {
            Some(serde_json::Value::String(text)) => Ok(text),
            Some(serde_json::Value::Bool(false)) => Err(tree::large()),
            _ => Err(t("Open a JSON document in Chromium or paste JSON below.")),
        }
    }
}

pub(super) struct Page {
    pub(super) items: Vec<Source>,
    index: usize,
    total: usize,
}

impl Page {
    pub(super) fn new(app: &AppCoordinator, origin: &Origin, index: usize) -> Self {
        let state = app.shown_state();
        let mut tabs = state.view_tabs(origin.window.as_str(), Some(&origin.profile));
        tabs.retain(|tab| eligible(&state, tab, origin));
        tabs.sort_by_key(|t| std::cmp::Reverse(t.last_active_at));
        let total = tabs.len();
        let index = index.min(total.saturating_sub(1) / PAGE);
        let items = tabs
            .into_iter()
            .skip(index * PAGE)
            .take(PAGE)
            .filter_map(|tab| Source::from(app, origin, tab))
            .collect();
        Self {
            items,
            index,
            total,
        }
    }

    pub(super) fn panel(self, message: &str) -> Panel {
        let mut panel = Panel::new(message);
        let mut head =
            Row::new(t("Open tabs"), self.total.to_string()).button(t("Paste JSON"), "paste");
        if self.index > 0 {
            head = head.button(t("Previous"), format!("tabs:{}", self.index - 1));
        }
        if self.index + 1 < self.total.div_ceil(PAGE) {
            head = head.button(t("Next"), format!("tabs:{}", self.index + 1));
        }
        panel.rows.push(head.section());
        for source in self.items {
            let path = url::Url::parse(&source.url)
                .ok()
                .map_or_else(String::new, |url| tree::excerpt(url.path(), 96));
            panel.rows.push(Row::new(source.site, path).button(
                t("View JSON"),
                format!("open:{}:{}", self.index, source.stamp),
            ));
        }
        panel
    }
}
