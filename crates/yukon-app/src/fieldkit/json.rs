use std::collections::VecDeque;
use std::time::Duration;

use uuid::Uuid;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::fieldkit::Prompt;
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, marker, valid};
use crate::coordinator::AppCoordinator;
use source::{Page, Source};
use view::Viewer;

mod source;
#[cfg(test)]
mod tests;
mod tree;
mod view;

const RETENTION: Duration = Duration::from_secs(10 * 60);
const MAX_WINDOWS: usize = 4;

#[derive(Default)]
pub(super) struct State {
    slots: VecDeque<Slot>,
}

struct Slot {
    origin: Origin,
    navigation: u64,
    id: Uuid,
    token: Uuid,
    source: Option<(TabId, u64, u64)>,
    viewer: Option<Viewer>,
}

impl Slot {
    fn current(&self, browser: &BrowserState) -> bool {
        valid(browser, &self.origin)
            && browser.tab(self.origin.tab.as_str()).is_some_and(|tab| {
                tab.page.nav_seq == self.navigation && tab.live.account.is_none()
            })
            && self.source.as_ref().is_none_or(|(id, _, nav)| {
                browser.tab(id.as_str()).is_some_and(|tab| {
                    tab.window_id == self.origin.window
                        && tab.page.nav_seq == *nav
                        && tab.live.account.is_none()
                        && marker::readable(tab, &self.origin.profile)
                })
            })
    }

    fn new(app: &AppCoordinator, origin: &Origin, source: Option<&Source>) -> Option<Self> {
        let browser = app.shown_state();
        let data = match source {
            Some(s) => Some((
                s.tab.clone(),
                s.stamp,
                browser.tab(s.tab.as_str())?.page.nav_seq,
            )),
            None => None,
        };
        let slot = Self {
            origin: origin.clone(),
            navigation: browser.tab(origin.tab.as_str())?.page.nav_seq,
            id: Uuid::new_v4(),
            token: Uuid::new_v4(),
            source: data,
            viewer: None,
        };
        slot.current(&browser).then_some(slot)
    }
}

pub(super) fn observe(app: &AppCoordinator, browser: &BrowserState) {
    app.fieldkit
        .json
        .lock()
        .slots
        .retain(|slot| slot.current(browser));
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.slots.retain(|slot| !remove(&slot.origin.profile));
}

impl State {
    fn forget(&mut self, window: &WindowId) {
        self.slots.retain(|slot| slot.origin.window != *window)
    }

    fn start(&mut self, slot: Slot) {
        self.forget(&slot.origin.window);
        self.slots.push_front(slot);
        self.slots.truncate(MAX_WINDOWS);
    }

    fn expire(&mut self, id: Uuid) {
        self.slots.retain(|slot| slot.id != id);
    }
}

fn changed() -> &'static str {
    t("JSON view expired or changed. Open the document again.")
}

fn paste(error: Option<&str>, input: &str) -> Panel {
    let mut panel = Panel::new(
        error.unwrap_or_else(|| t("Paste up to 8 KB of JSON. Processing stays on this device.")),
    );
    panel.prompt = Some(Prompt {
        placeholder: t("Paste JSON").to_owned(),
        value: input.to_owned(),
        submit: "parse".into(),
        button: t("View JSON").into(),
    });
    panel
        .rows
        .push(Row::new(t("Open tabs"), "").button(t("Back"), "tabs:0"));
    panel
}

fn schedule(app: &AppCoordinator, id: Uuid) {
    let Some(executor) = app.background_executor.get().cloned() else {
        return;
    };
    let weak = app.weak();
    app.spawn_uncounted(async move {
        executor.timer(RETENTION).await;
        if let Some(app) = weak.upgrade() {
            app.fieldkit.json.lock().expire(id);
        }
    });
}

async fn open(
    app: &AppCoordinator,
    origin: &Origin,
    source: Option<Source>,
    input: &str,
) -> Result<Panel, &'static str> {
    let slot = Slot::new(app, origin, source.as_ref()).ok_or_else(changed)?;
    let id = slot.id;
    let token = slot.token;
    app.fieldkit.json.lock().start(slot);
    let result = if let Some(source) = source {
        source
            .read(app, origin)
            .await
            .and_then(|text| Viewer::new(&text, &source.site))
    } else {
        Viewer::new(input, t("Pasted text"))
    };
    let viewer = result.inspect_err(|_| app.fieldkit.json.lock().expire(id))?;
    let panel = viewer.panel(&token.to_string(), false);
    let browser = app.shown_state();
    {
        let mut state = app.fieldkit.json.lock();
        let slot = state
            .slots
            .iter_mut()
            .find(|slot| slot.id == id && slot.current(&browser))
            .ok_or_else(changed)?;
        slot.viewer = Some(viewer);
    }
    schedule(app, id);
    Ok(panel)
}

fn operate(
    app: &AppCoordinator,
    origin: &Origin,
    parts: &[&str],
    input: &str,
) -> Result<Panel, &'static str> {
    let (command, token, arg) = match parts {
        [command, token] => (*command, *token, None),
        [command, token, arg] => (
            *command,
            *token,
            Some(arg.parse::<usize>().map_err(|_| changed())?),
        ),
        _ => return Err(changed()),
    };
    let token = token.parse::<Uuid>().map_err(|_| changed())?;
    let browser = app.shown_state();
    let mut slot = {
        let mut state = app.fieldkit.json.lock();
        let i = state
            .slots
            .iter()
            .position(|s| {
                s.token == token
                    && s.origin.profile == origin.profile
                    && s.origin.window == origin.window
                    && s.origin.tab == origin.tab
            })
            .ok_or_else(changed)?;
        state.slots.remove(i).ok_or_else(changed)?
    };
    if !slot.current(&browser)
        || slot.source.as_ref().is_some_and(|(id, stamp, _)| {
            Source::current(app, origin, id).map(|s| s.stamp) != Some(*stamp)
        })
    {
        return Err(changed());
    }
    let viewer = slot.viewer.as_mut().ok_or_else(changed)?;
    let clipboard = viewer.change(command, arg, input)?;
    slot.token = Uuid::new_v4();
    let panel = viewer.panel(&slot.token.to_string(), clipboard.is_some());
    if let Some(path) = clipboard {
        app.copy_text(path);
    }
    app.fieldkit.json.lock().start(slot);
    Ok(panel)
}

async fn handle(
    app: &AppCoordinator,
    origin: &Origin,
    action: &str,
    input: &str,
) -> Result<Panel, &'static str> {
    let parts: Vec<_> = action.split(':').collect();
    let number = |n: &str| n.parse::<usize>().map_err(|_| changed());
    match parts.as_slice() {
        [""] => {
            app.fieldkit.json.lock().forget(&origin.window);
            if let Some(source) = Source::current(app, origin, &origin.tab) {
                open(app, origin, Some(source), "").await
            } else {
                Ok(Page::new(app, origin, 0)
                    .panel(t("Choose a JSON tab or paste your own document.")))
            }
        }
        ["tabs", n] => {
            app.fieldkit.json.lock().forget(&origin.window);
            Ok(Page::new(app, origin, number(n)?)
                .panel(t("Choose a JSON tab or paste your own document.")))
        }
        ["open", n, stamp] => {
            let stamp = stamp.parse::<u64>().map_err(|_| changed())?;
            let src = Page::new(app, origin, number(n)?)
                .items
                .into_iter()
                .find(|s| s.stamp == stamp)
                .ok_or_else(changed)?;
            open(app, origin, Some(src), "").await
        }
        ["paste"] => {
            app.fieldkit.json.lock().forget(&origin.window);
            Ok(paste(None, ""))
        }
        ["parse"] => match open(app, origin, None, input).await {
            Ok(panel) => Ok(panel),
            Err(message) => Ok(paste(Some(message), input)),
        },
        _ => operate(app, origin, &parts, input),
    }
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    let browser = app.shown_state();
    let Some(active) = browser.active_tab(window.as_str()) else {
        return Panel::new(changed());
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: active.id.clone(),
    };
    if !valid(&browser, &origin)
        || browser.focus_order.first() != Some(window)
        || active.live.account.is_some()
        || input.len() > 8192
    {
        return Panel::new(changed());
    }
    match handle(app, &origin, action, input).await {
        Ok(panel) => panel,
        Err(message) => Page::new(app, &origin, 0).panel(message),
    }
}
