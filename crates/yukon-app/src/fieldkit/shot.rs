use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

use futures::future::{Either, select};
use yukon_state::model::PageEngine;
use yukon_state::tabs::Tab;
use yukon_state::{Action, BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;
use yukon_ui::window::capture::CaptureMode;

use super::{Origin, Panel, Row, Tool, safe_url, valid};
use crate::coordinator::AppCoordinator;

#[cfg(test)]
mod tests;

const PAGE: usize = 16;

pub(super) fn target(
    app: &AppCoordinator,
    browser: &BrowserState,
    origin: &Origin,
    tab: &Tab,
) -> Option<u64> {
    if tab.window_id != origin.window
        || tab.profile_id != origin.profile
        || tab.is_incognito()
        || tab.live.loading
        || tab.live.peek
        || tab.live.discarded
        || !tab.page.has_page()
        || !safe_url(&tab.url)
        || !crate::capture::captures_frames(&tab.url)
        || yukon_state::engines::page_engine_of(browser, tab) != PageEngine::Chromium
    {
        return None;
    }
    let mut key = DefaultHasher::new();
    (
        &origin.tab,
        &origin.window,
        &origin.profile,
        &tab.id,
        &tab.url,
        tab.profile_generation,
        tab.page.navigation_seq()?,
        app.engine_tab(&tab.id)?,
        app.bridge.lock().readers.document(&tab.id),
        app.fieldkit.generation(),
    )
        .hash(&mut key);
    Some(key.finish())
}

pub(super) fn ready(app: &AppCoordinator, tab: &Tab) -> bool {
    let (Some(engine), Some(id), Some(owner)) = (
        app.engine(),
        app.engine_tab(&tab.id),
        app.engine_profile(&tab.profile_id),
    ) else {
        return false;
    };
    engine.tab_info(id).is_ok_and(|info| {
        info.profile == Some(owner)
            && !info.closed
            && !info.discarded
            && !info.frozen
            && (info.committed_url.is_empty() || info.committed_url == tab.url)
    }) && engine
        .profile_info(owner)
        .is_ok_and(|info| !info.off_the_record && !info.destroyed)
}

#[derive(Debug, PartialEq, Eq)]
enum Stage {
    Wait,
    Start,
    Cancel,
    Failed,
}

struct Pending {
    origin: Origin,
    page: TabId,
    key: u64,
    mode: CaptureMode,
}

impl Pending {
    fn stage(&self, app: &AppCoordinator, expired: bool) -> Stage {
        let state = app.shown_state();
        let window = &self.origin.window;
        let Some(active) = state.active_tab(window.as_str()) else {
            return Stage::Cancel;
        };
        if active.id != self.page
            || app.is_shutting_down()
            || app.capture_shown_in(window).is_some()
        {
            return Stage::Cancel;
        }
        if expired || target(app, &state, &self.origin, active) != Some(self.key) {
            return Stage::Failed;
        }
        if !app.page_presented_in(window, &self.page) {
            Stage::Wait
        } else if ready(app, active) {
            Stage::Start
        } else {
            Stage::Failed
        }
    }

    fn wait_for_page(self, app: &AppCoordinator) {
        let stage = self.stage(app, false);
        if stage != Stage::Wait {
            self.finish(app, stage);
            return;
        }
        let Some(executor) = app.background_executor.get().cloned() else {
            self.finish(app, Stage::Failed);
            return;
        };
        let (id, ready) = app
            .bridge
            .lock()
            .leaving_pages
            .await_page(&self.origin.window, &self.page);
        let weak = app.weak();
        app.spawn(async move {
            let timeout = executor.timer(Duration::from_millis(1500));
            let expired = match select(ready, std::pin::pin!(timeout)).await {
                Either::Left((Ok(()), _)) => false,
                Either::Left((Err(_), _)) => return,
                Either::Right(_) => true,
            };
            let Some(app) = weak.upgrade() else { return };
            if expired {
                app.bridge
                    .lock()
                    .leaving_pages
                    .forget_page(&self.origin.window, id);
            }
            self.finish(&app, self.stage(&app, expired));
        });
    }

    fn finish(&self, app: &AppCoordinator, stage: Stage) {
        let window = &self.origin.window;
        if stage == Stage::Cancel
            || (stage == Stage::Start && app.start_capture_as(window, &self.page, self.mode))
        {
            return;
        }
        app.capture_toast(
            window,
            t("The page changed. Choose it again to capture.").to_owned(),
            crate::capture::FAILED_SYMBOL,
            None,
        );
    }
}

fn launch(app: &AppCoordinator, origin: &Origin, tab: &Tab, key: u64, mode: CaptureMode) -> bool {
    let browser = app.shown_state();
    if !valid(&browser, origin)
        || !ready(app, tab)
        || target(app, &browser, origin, tab) != Some(key)
        || app.capture_shown_in(&origin.window).is_some()
    {
        return false;
    }
    if app
        .dispatch_action(Action::ActivateTab {
            tab: tab.id.clone(),
        })
        .is_err()
    {
        return false;
    }
    let pending = Pending {
        origin: origin.clone(),
        page: tab.id.clone(),
        key,
        mode,
    };
    app.post(move |app| pending.wait_for_page(app));
    true
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let browser = app.shown_state();
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return Panel::default();
    };
    let origin = Origin {
        tab: tab.id.clone(),
        profile: profile.clone(),
        window: window.clone(),
    };
    if !valid(&browser, &origin) {
        return Panel::default();
    }
    let (mode, intro, button) = match tool {
        Tool::Shot => (
            CaptureMode::Shot,
            t("Choose a page, then click an element or drag an area to annotate it."),
            t("Capture"),
        ),
        Tool::Ocr => (
            CaptureMode::Ocr,
            t(
                "Choose a page, then click an image or drag over text. Recognition runs on this Mac.",
            ),
            t("Read text"),
        ),
        _ => return Panel::default(),
    };
    let mut tabs = browser.view_tabs(window.as_str(), Some(profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let tabs = tabs
        .iter()
        .filter_map(|tab| Some((tab, target(app, &browser, &origin, tab)?)))
        .collect::<Vec<_>>();
    if let Some(action) = action.strip_prefix("select/") {
        if let Ok(key) = action.parse::<u64>()
            && let Some((tab, _)) = tabs.iter().find(|(_, id)| *id == key)
            && launch(app, &origin, tab, key, mode)
        {
            return Panel {
                dismiss: true,
                ..Panel::default()
            };
        }
        return Panel::new(t("The page changed. Choose it again to capture."));
    }
    if tabs.is_empty() {
        return Panel::new(t(
            "Open a regular Chromium page in this window and wait for it to load.",
        ));
    }
    let total = tabs.len();
    let start = action
        .strip_prefix("list/")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| *n < total)
        .unwrap_or(0);
    let mut panel = Panel::new(intro);
    for (tab, key) in tabs.into_iter().skip(start).take(PAGE) {
        let host = yukon_state::omnibox::url::host_of(&tab.url);
        let title = tab.own_title();
        let label = if title.trim().is_empty() || title.starts_with("http") {
            host.as_str()
        } else {
            title.trim()
        };
        panel.rows.push(
            Row::new(label.chars().take(80).collect::<String>(), host)
                .button(button, format!("select/{key}")),
        );
    }
    if total > PAGE {
        let end = (start + PAGE).min(total);
        let next = if end == total { 0 } else { end };
        panel.rows.push(
            Row::new(format!("{}–{end} / {total}", start + 1), "")
                .button(t("More tabs"), format!("list/{next}")),
        );
    }
    panel
}
