use std::time::Duration;

use futures::channel::oneshot;
use serde_json::Value;
use yukon_engine::EngineTabId;
use yukon_state::model::PageEngine;
use yukon_ui::fieldkit::{CinemaSample, Tool};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Request, Row, curtain, valid};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};

#[cfg(test)]
mod tests;

const SCRIPT: &str = include_str!("cinema/page.js");
const WORLD: PageWorld = PageWorld {
    name: "Yukon cinema player",
    deadline: Duration::from_millis(650),
};

type Player = [u16; 4];

fn decode(value: Value) -> Option<Player> {
    let [x, y, width, height]: Player = serde_json::from_value(value).ok()?;
    (x.checked_add(width)? <= 10_000 && y.checked_add(height)? <= 10_000 && width > 0 && height > 0)
        .then_some([x, y, width, height])
}

#[derive(PartialEq, Eq)]
struct Source {
    engine: EngineTabId,
    profile_generation: u64,
    document: u64,
    committed: i32,
    epoch: u64,
    url: String,
}

fn source(app: &AppCoordinator, origin: &Origin, navigation: u64) -> Option<Source> {
    let state = app.shown_state();
    let tab = state.tab(origin.tab.as_str())?;
    if app.is_shutting_down()
        || !valid(&state, origin)
        || state.focus_order.first() != Some(&origin.window)
        || tab.window_id != origin.window
        || tab.page.nav_seq != navigation
        || !curtain::eligible(tab)
        || state.shown_peek(origin.window.as_str()).is_some()
        || state.split_of(origin.tab.as_str()).is_some()
        || yukon_state::engines::page_engine_of(&state, tab) != PageEngine::Chromium
        || app.curtain_active()
        || app.private_lock(&origin.window).is_some()
        || AppCoordinator::private_tab_locked_in(&state, &origin.tab)
        || !app.page_presented_in(&origin.window, &origin.tab)
    {
        return None;
    }
    let engine = app.engine()?;
    let owner = app.engine_profile(&origin.profile)?;
    let target = app.engine_tab(&origin.tab)?;
    let profile = engine.profile_info(owner).ok()?;
    let info = engine.tab_info(target).ok()?;
    if profile.off_the_record
        || profile.destroyed
        || info.profile != Some(owner)
        || info.closed
        || info.discarded
        || info.frozen
        || info.loading
        || info.url != tab.url
        || info.committed_url != tab.url
    {
        return None;
    }
    Some(Source {
        engine: target,
        profile_generation: tab.profile_generation,
        document: app.bridge.lock().readers.document(&origin.tab),
        committed: info.committed_document_count,
        epoch: app.fieldkit.generation(),
        url: tab.url.clone(),
    })
}

async fn read(app: &AppCoordinator, origin: &Origin, navigation: u64) -> Option<Player> {
    let before = source(app, origin, navigation)?;
    let site = url::Url::parse(&before.url)
        .ok()?
        .origin()
        .ascii_serialization();
    let script = format!("({SCRIPT})({})", serde_json::json!(site));
    let engine = app.engine()?;
    let (result, _) = evaluate_in_world(engine.as_ref(), before.engine, None, WORLD, &script).await;
    let rect = decode(result?)?;
    (before == source(app, origin, navigation)?).then_some(rect)
}

impl AppCoordinator {
    pub(crate) fn cinema_video(&self, origin: Origin, navigation: u64) -> CinemaSample {
        let (mut sender, receiver) = oneshot::channel();
        let weak = self.weak();
        self.spawn_uncounted(async move {
            let Some(app) = weak.upgrade() else { return };
            let video = match futures::future::select(
                std::pin::pin!(sender.cancellation()),
                std::pin::pin!(read(&app, &origin, navigation)),
            )
            .await
            {
                futures::future::Either::Left(_) => return,
                futures::future::Either::Right((result, _)) => result,
            };
            let _ = sender.send(video);
        });
        receiver
    }
}

pub(super) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    if request.tool != Tool::Cinema || !request.action.is_empty() || !app.accepts_tool(request) {
        return Panel::new(t("Reopen this tool from the compass."));
    }
    let video = read(app, &request.origin, request.navigation).await;
    let (message, row) = if video.is_some() {
        (
            t("Dim the page around the video and hide the browser controls. Press Esc to exit."),
            Row::new(t("Video in view"), "").button(t("Start watching"), "cinema:enter"),
        )
    } else {
        (
            t(
                "Cinema mode needs a visible video in a single Chromium tab. Scroll to the player and try again.",
            ),
            Row::new(t("No video in view"), "").button(t("Try again"), ""),
        )
    };
    Panel {
        video,
        rows: vec![row],
        ..Panel::new(message)
    }
}
