use std::collections::{HashMap, hash_map::RandomState};
use std::hash::BuildHasher;
use std::sync::Arc;

use futures::channel::oneshot;
use yukon_state::model::Orientation;
use yukon_state::{Action, BrowserState, ProfileId, SplitId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, valid};
use crate::coordinator::AppCoordinator;
use link::{Pair, Source};
use page::Page;

mod link;
mod page;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    links: HashMap<SplitId, Link>,
    tokens: RandomState,
    serial: u64,
}

struct Link {
    pair: Arc<Pair>,
    _stop: oneshot::Sender<()>,
}

impl State {
    fn forget(&mut self, split: &SplitId, serial: u64) -> bool {
        if self
            .links
            .get(split)
            .is_some_and(|l| l.pair.serial == serial)
        {
            self.links.remove(split);
            return true;
        }
        false
    }
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.links.retain(|_, link| !remove(&link.pair.profile));
}

pub(super) fn observe(state: &mut State, browser: &BrowserState) {
    state.links.retain(|_, link| link.pair.listed(browser));
}

pub(super) fn linked(state: &State, window: &WindowId, split: &SplitId) -> bool {
    state
        .links
        .get(split)
        .is_some_and(|link| &link.pair.window == window)
}

fn repaint(app: &AppCoordinator, window: &WindowId) {
    app.touch(window.clone());
    app.wake();
}

pub(super) fn unlink(app: &AppCoordinator, window: &WindowId, split: &SplitId) -> bool {
    let mut state = app.fieldkit.scroll.lock();
    if !linked(&state, window, split) {
        return false;
    }
    state.links.remove(split);
    drop(state);
    repaint(app, window);
    true
}

struct Choice {
    source: Source,
    split: Option<SplitId>,
    key: u64,
    title: String,
    host: String,
}

fn choices(app: &AppCoordinator, origin: &Origin) -> Vec<Choice> {
    let state = app.shown_state();
    let tokens = app.fieldkit.scroll.lock().tokens.clone();
    let mut tabs = state.view_tabs(origin.window.as_str(), Some(&origin.profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    tabs.into_iter()
        .filter_map(|tab| {
            if tab.window_id != origin.window {
                return None;
            }
            let split = state.split_of(tab.id.as_str());
            if split.is_some_and(|s| s.pane_count() != 2) {
                return None;
            }
            let split = split.map(|s| s.id.clone());
            let source = Source::new(app, &state, tab)?;
            let host = url::Url::parse(&tab.url).ok()?.host_str()?.to_owned();
            let key = tokens.hash_one((&origin.window, &origin.profile, &source, &split));
            let title: String = tab.own_title().chars().take(72).collect();
            let title = if title.is_empty() {
                host.clone()
            } else {
                title
            };
            Some(Choice {
                source,
                split,
                key,
                title,
                host,
            })
        })
        .collect()
}

fn compatible(a: &Choice, b: &Choice) -> bool {
    a.key != b.key
        && a.source.tab != b.source.tab
        && a.source.engine != b.source.engine
        && a.split == b.split
}

fn render(state: &State, tabs: &[Choice], first: Option<u64>, start: usize) -> Panel {
    const PER_PAGE: usize = 20;
    let picked = tabs
        .iter()
        .find(|c| Some(c.key) == first && c.split.is_none());
    let mut panel = Panel::new(if picked.is_some() {
        t("Choose the second page. Both tabs will open side by side with linked scrolling.")
    } else {
        t(
            "Link an existing split or choose two tabs in this window. Scroll either page to move both.",
        )
    });
    if let Some(choice) = picked {
        panel.rows.push(
            Row::new(choice.title.clone(), choice.host.clone()).button(t("Change first page"), ""),
        );
    } else {
        for (index, a) in tabs.iter().enumerate() {
            let Some(split) = &a.split else { continue };
            let Some(b) = tabs[index + 1..].iter().find(|b| compatible(a, b)) else {
                continue;
            };
            let row = Row::new(
                format!("{} ↔ {}", a.title, b.title),
                format!("{} · {}", a.host, b.host),
            );
            panel.rows.push(if let Some(link) = state.links.get(split) {
                row.button(t("Unlink scrolling"), format!("stop/{}", link.pair.serial))
            } else {
                row.button(t("Link scrolling"), format!("link/{}/{}", a.key, b.key))
            });
        }
    }
    let mut free = tabs
        .iter()
        .filter(|t| t.split.is_none() && Some(t.key) != first);
    let total = free.clone().count();
    if total > usize::from(picked.is_none()) {
        let start = if start < total { start } else { 0 };
        for tab in free.by_ref().skip(start).take(PER_PAGE) {
            let row = Row::new(tab.title.clone(), tab.host.clone());
            panel.rows.push(if let Some(a) = picked {
                row.button(t("Split and link"), format!("link/{}/{}", a.key, tab.key))
            } else {
                row.button(t("Choose first page"), format!("choose/{}", tab.key))
            });
        }
        if total > PER_PAGE {
            let next = if start + PER_PAGE < total {
                start + PER_PAGE
            } else {
                0
            };
            let route = picked.map_or_else(|| "list".to_owned(), |a| format!("choose/{}", a.key));
            panel.rows.push(
                Row::new(
                    format!("{}–{} / {total}", start + 1, (start + PER_PAGE).min(total)),
                    "",
                )
                .button(t("More tabs"), format!("{route}/{next}")),
            );
        }
    }
    if panel.rows.is_empty() {
        return Panel::new(t(
            "Open two regular Chromium web pages in this window to link their scrolling.",
        ));
    }
    panel
}

fn ready(app: &AppCoordinator, origin: &Origin, a: &Choice, b: &Choice, epoch: u64) -> bool {
    let browser = app.shown_state();
    if epoch != app.fieldkit.generation() || !valid(&browser, origin) || !compatible(a, b) {
        return false;
    }
    let Some(owner) = app.engine_profile(&origin.profile) else {
        return false;
    };
    let Some(engine) = app.engine() else {
        return false;
    };
    engine
        .profile_info(owner)
        .is_ok_and(|p| !p.destroyed && !p.off_the_record)
        && [a, b].iter().all(|c| {
            let id = c.source.tab.as_str();
            browser.tab(id).is_some_and(|tab| {
                tab.window_id == origin.window
                    && tab.profile_id == origin.profile
                    && Source::new(app, &browser, tab).as_ref() == Some(&c.source)
                    && browser.split_of(id).map(|s| &s.id) == c.split.as_ref()
                    && browser.split_of(id).is_none_or(|s| s.pane_count() == 2)
            }) && engine.tab_info(c.source.engine).is_ok_and(|info| {
                info.profile == Some(owner) && !info.closed && !info.frozen && !info.discarded
            })
        })
}

fn show_pair(app: &AppCoordinator, a: &Choice, b: &Choice) -> Option<SplitId> {
    let split = match &a.split {
        Some(id) => id.clone(),
        None => {
            app.dispatch_action(Action::SplitTabs {
                tabs: vec![a.source.tab.clone(), b.source.tab.clone()],
                orientation: Orientation::Horizontal,
            })
            .ok()?
            .split?
        }
    };
    app.dispatch_action(Action::ActivateTab {
        tab: a.source.tab.clone(),
    })
    .ok()?;
    Some(split)
}

async fn connect(app: &AppCoordinator, origin: &Origin, a: &Choice, b: &Choice) -> Option<()> {
    let epoch = app.fieldkit.generation();
    if !ready(app, origin, a, b, epoch) {
        return None;
    }
    let serial = {
        let mut state = app.fieldkit.scroll.lock();
        if a.split
            .as_ref()
            .is_some_and(|id| state.links.contains_key(id))
        {
            return None;
        }
        state.serial += 1;
        state.serial
    };
    let engine = app.engine()?;
    let (left, right) = futures::join!(
        Page::open(engine.as_ref(), a.source.engine, &a.source.url, serial),
        Page::open(engine.as_ref(), b.source.engine, &b.source.url, serial),
    );
    let split = if left.is_some() && right.is_some() && ready(app, origin, a, b, epoch) {
        show_pair(app, a, b)
    } else {
        None
    };
    match (left, right, split) {
        (Some(left), Some(right), Some(split)) => {
            let pair = Pair {
                window: origin.window.clone(),
                profile: origin.profile.clone(),
                sources: [a.source.clone(), b.source.clone()],
                split,
                serial,
            };
            pair.start(app, engine, [left, right]);
            Some(())
        }
        (left, right, _) => {
            for page in [left, right].into_iter().flatten() {
                page.stop(engine.as_ref()).await;
            }
            None
        }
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
    let browser = app.shown_state();
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return Panel::default();
    };
    let origin = Origin {
        tab: tab.id.clone(),
        window: window.clone(),
        profile: profile.clone(),
    };
    if !valid(&browser, &origin) {
        return Panel::default();
    }
    let tabs = choices(app, &origin);
    let mut parts = action.split('/');
    let op = parts.next().unwrap_or("");
    let mut number = || parts.next().and_then(|s| s.parse::<u64>().ok());
    let mut first = None;
    let mut start = 0;
    match op {
        "link" => {
            let (one, two) = (number(), number());
            if let Some(a) = tabs.iter().find(|t| Some(t.key) == one)
                && let Some(b) = tabs.iter().find(|t| Some(t.key) == two)
                && connect(app, &origin, a, b).await.is_some()
            {
                return Panel::new(t("Scrolling linked."));
            }
            return Panel::new(t(
                "The pages changed or could not be linked. Refresh and try again.",
            ));
        }
        "stop" => {
            let serial = number();
            let split = app
                .fieldkit
                .scroll
                .lock()
                .links
                .values()
                .find(|l| {
                    Some(l.pair.serial) == serial
                        && &l.pair.profile == profile
                        && &l.pair.window == window
                })
                .map(|l| l.pair.split.clone());
            if let Some(split) = split {
                unlink(app, window, &split);
            }
        }
        "choose" | "list" => {
            if op == "choose" {
                first = number();
            }
            start = number().unwrap_or(0) as usize;
        }
        _ => {}
    }
    render(&app.fieldkit.scroll.lock(), &tabs, first, start)
}
