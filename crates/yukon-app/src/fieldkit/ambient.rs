use std::time::Duration;

use futures::channel::oneshot;
use serde_json::Value;
use yukon_engine::EngineTabId;
use yukon_state::model::PageEngine;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_ui::fieldkit::AmbientSample;

use super::{Origin, safe_url, shot, valid};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};

#[cfg(test)]
mod tests;

const SCRIPT: &str = include_str!("ambient/page.js");
const WORLD: PageWorld = PageWorld {
    name: "Yukon ambient colors",
    deadline: Duration::from_millis(650),
};

type Colors = ([u32; 3], bool);

fn decode(reply: Value) -> Option<Colors> {
    let colors: Colors = serde_json::from_value(reply).ok()?;
    colors.0.iter().all(|n| *n <= 0xffffff).then_some(colors)
}

#[derive(PartialEq, Eq)]
struct Source {
    engine: EngineTabId,
    generation: u64,
    document: u64,
    epoch: u64,
    url: String,
}

fn eligible(tab: &Tab, navigation: u64) -> bool {
    tab.page.nav_seq == navigation
        && tab.page.has_page()
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.live.navigation.is_none()
        && tab.live.account.is_none()
        && tab.live.security != SecurityState::Dangerous
        && safe_url(&tab.url)
}

fn source(app: &AppCoordinator, origin: &Origin, navigation: u64) -> Option<Source> {
    let state = app.shown_state();
    let tab = state.tab(origin.tab.as_str())?;
    if app.is_shutting_down()
        || !valid(&state, origin)
        || state.focus_order.first() != Some(&origin.window)
        || tab.window_id != origin.window
        || !eligible(tab, navigation)
        || state.shown_peek(origin.window.as_str()).is_some()
        || yukon_state::engines::page_engine_of(&state, tab) != PageEngine::Chromium
        || !app.atmosphere(&origin.profile).ambient
        || app.curtain_active()
        || app.private_lock(&origin.window).is_some()
        || AppCoordinator::private_tab_locked_in(&state, &origin.tab)
        || !app.page_presented_in(&origin.window, &origin.tab)
        || !shot::ready(app, tab)
    {
        return None;
    }
    Some(Source {
        engine: app.engine_tab(&origin.tab)?,
        generation: tab.profile_generation,
        document: app.bridge.lock().readers.document(&origin.tab),
        epoch: app.fieldkit.generation(),
        url: tab.url.clone(),
    })
}

async fn read(app: &AppCoordinator, origin: &Origin, navigation: u64) -> Option<Colors> {
    let before = source(app, origin, navigation)?;
    let site = url::Url::parse(&before.url)
        .ok()?
        .origin()
        .ascii_serialization();
    let script = format!("({SCRIPT})({})", serde_json::json!(site));
    let engine = app.engine()?;
    let (result, _) = evaluate_in_world(engine.as_ref(), before.engine, None, WORLD, &script).await;
    let colors = decode(result?)?;
    (before == source(app, origin, navigation)?).then_some(colors)
}

impl AppCoordinator {
    pub(crate) fn ambient_colors(&self, origin: Origin, navigation: u64) -> AmbientSample {
        let (sender, receiver) = oneshot::channel();
        let weak = self.weak();
        self.spawn_uncounted(async move {
            let Some(app) = weak.upgrade() else { return };
            if !sender.is_canceled() {
                let _ = sender.send(read(&app, &origin, navigation).await);
            }
        });
        receiver
    }
}
