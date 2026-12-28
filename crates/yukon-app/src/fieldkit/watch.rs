use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use futures::{StreamExt, stream};
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::t;

use crate::coordinator::AppCoordinator;

use super::{Origin, Panel, Row, Tool, valid};
use source::{Sample, Source};

mod source;
#[cfg(test)]
mod tests;

const PER_TOOL: usize = 12;
const TOTAL: usize = 64;
const PAGE_SIZE: usize = 24;

#[derive(Default)]
pub(super) struct State {
    entries: Vec<Watch>,
    next: u64,
    tokens: RandomState,
    round: u64,
}

struct Watch {
    id: u64,
    tool: Tool,
    source: Source,
    host: String,
    sample: Sample,
    previous: Option<String>,
    stale: bool,
}

impl Watch {
    fn row(&self) -> Row {
        let title = if self.stale {
            format!("{} · {}", t("Updates paused"), self.host)
        } else {
            self.host.clone()
        };
        let detail = match &self.previous {
            Some(old) => format!("{old} → {}", self.sample.text),
            None => self.sample.text.clone(),
        };
        Row::new(title, detail)
    }

    fn refresh(&mut self, sample: Option<Sample>) -> Option<(ProfileId, String)> {
        self.stale = sample.is_none();
        let sample = sample?;
        if sample.text == self.sample.text {
            return None;
        }
        let old = std::mem::replace(&mut self.sample, sample);
        if self.tool != Tool::Radar {
            return None;
        }
        self.previous = Some(old.text);
        Some((
            self.source.profile.clone(),
            format!("{} · {}", t("Radar detected a change"), self.host),
        ))
    }
}

impl State {
    fn saved(&self, profile: &ProfileId, tool: Tool) -> impl Iterator<Item = &Watch> {
        self.entries
            .iter()
            .rev()
            .filter(move |entry| entry.tool == tool && &entry.source.profile == profile)
    }

    fn save(&mut self, tool: Tool, source: Source, sample: Sample) -> &'static str {
        self.entries.retain(|entry| {
            entry.tool != tool || entry.source != source || !entry.sample.same_fragment(&sample)
        });
        if self.entries.len() >= TOTAL || self.saved(&source.profile, tool).count() >= PER_TOOL {
            return t("Remove a saved fragment before adding another.");
        }
        self.next += 1;
        self.entries.push(Watch {
            id: self.next,
            tool,
            host: source.host(),
            source,
            sample,
            previous: None,
            stale: false,
        });
        if tool == Tool::Tiles {
            t("Live tile pinned for this session. Keep the source tab open.")
        } else {
            t("Radar is watching this selection for this session. Keep the source tab open.")
        }
    }

    fn remove(&mut self, profile: &ProfileId, tool: Tool, id: u64) {
        self.entries.retain(|entry| {
            entry.id != id || entry.tool != tool || &entry.source.profile != profile
        });
    }

    fn refresh(
        &mut self,
        round: u64,
        id: u64,
        sample: Option<Sample>,
    ) -> Option<(ProfileId, String)> {
        if self.round != round {
            return None;
        }
        self.entries
            .iter_mut()
            .find(|entry| entry.id == id)?
            .refresh(sample)
    }
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.round += 1;
    state.entries.retain(|e| !remove(&e.source.profile));
    state.tokens = RandomState::new();
}

pub(super) fn active(state: &State) -> bool {
    !state.entries.is_empty()
}

pub(super) fn tiles(state: &State, profile: &ProfileId) -> Vec<Row> {
    state
        .saved(profile, Tool::Tiles)
        .take(3)
        .map(Watch::row)
        .collect()
}

pub(super) async fn tick(app: &AppCoordinator) -> Vec<(ProfileId, String)> {
    let (round, pending) = {
        let mut state = app.fieldkit.watch.lock();
        state.round += 1;
        let pending: Vec<_> = state
            .entries
            .iter()
            .map(|entry| (entry.id, entry.source.clone(), entry.sample.clone()))
            .collect();
        (state.round, pending)
    };
    let mut replies = stream::iter(pending)
        .map(|(id, source, sample)| async move {
            if app.fieldkit.watch.lock().round != round {
                return (id, None);
            }
            let reply = source.read(app, Some(&sample)).await;
            (id, reply)
        })
        .buffer_unordered(4);
    let mut notices = Vec::new();
    while let Some((id, sample)) = replies.next().await {
        let mut state = app.fieldkit.watch.lock();
        if state.round != round {
            return Vec::new();
        }
        if let Some(notice) = state.refresh(round, id, sample) {
            notices.push((id, notice));
        }
    }
    let state = app.fieldkit.watch.lock();
    notices
        .into_iter()
        .filter(|(id, _)| state.entries.iter().any(|entry| entry.id == *id))
        .map(|(_, notice)| notice)
        .collect()
}

fn candidates(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tokens: &RandomState,
) -> Vec<(String, Source, String)> {
    let browser = app.shown_state();
    let mut tabs = browser
        .tabs
        .values()
        .filter(|tab| {
            browser.windows.contains_key(&tab.window_id)
                && &tab.profile_id == profile
                && !tab.is_incognito()
        })
        .collect::<Vec<_>>();
    tabs.sort_by_key(|tab| {
        (
            &tab.window_id != window,
            std::cmp::Reverse(tab.last_active_at),
        )
    });
    tabs.into_iter()
        .filter_map(|tab| {
            let source = Source::open(app, profile, tab)?;
            let token = tokens.hash_one((&source, tab.page.nav_seq));
            let title = tab.own_title().chars().take(100).collect();
            Some((format!("pick.{token}"), source, title))
        })
        .collect()
}

async fn capture(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tool: Tool,
    action: &str,
) -> &'static str {
    let Some(origin) = app.store.read(|browser| {
        let tab = browser.active_tab(window.as_str())?;
        let origin = Origin {
            window: window.clone(),
            profile: profile.clone(),
            tab: tab.id.clone(),
        };
        valid(browser, &origin).then_some(origin)
    }) else {
        return t("The source tab changed. Select the fragment again.");
    };
    let tokens = app.fieldkit.watch.lock().tokens.clone();
    let Some((_, source, _)) = candidates(app, window, profile, &tokens)
        .into_iter()
        .find(|(key, _, _)| key == action)
    else {
        return t("The source tab changed. Select the fragment again.");
    };
    let Some(sample) = source.read(app, None).await else {
        return t("Select a short passage of visible text outside a form, then try again.");
    };
    let current = app.store.read(|browser| valid(browser, &origin));
    let mut state = app.fieldkit.watch.lock();
    if !current || tokens.hash_one(&source) != state.tokens.hash_one(&source) {
        return t("The source tab changed. Select the fragment again.");
    }
    state.save(tool, source, sample)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    if profile.is_incognito() || !matches!(tool, Tool::Tiles | Tool::Radar) {
        return Panel::default();
    }
    let message = if action.starts_with("pick.") {
        capture(app, window, profile, tool, action).await
    } else {
        if let Some(id) = action
            .strip_prefix("remove.")
            .and_then(|id| id.parse().ok())
        {
            app.fieldkit.watch.lock().remove(profile, tool, id);
        }
        if tool == Tool::Tiles {
            t(
                "Select text on a page and pin it here. Tiles update while that tab stays open in this session.",
            )
        } else {
            t(
                "Select text on a page and choose its tab here. Radar reports changes while that tab stays open in this session.",
            )
        }
    };
    let mut panel = Panel::new(message);
    let tokens = {
        let state = app.fieldkit.watch.lock();
        for entry in state.saved(profile, tool) {
            panel.rows.push(
                entry
                    .row()
                    .button(t("Remove"), format!("remove.{}", entry.id)),
            );
        }
        state.tokens.clone()
    };
    let sources = candidates(app, window, profile, &tokens);
    let count = sources.len();
    let start = action
        .strip_prefix("page.")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|start| *start < count)
        .unwrap_or(0);
    let label = if tool == Tool::Tiles {
        t("Pin selection")
    } else {
        t("Watch selection")
    };
    for (action, source, title) in sources.into_iter().skip(start).take(PAGE_SIZE) {
        panel
            .rows
            .push(Row::new(source.host(), title).button(label, action));
    }
    if count == 0 {
        panel.rows.push(Row::new(
            t("No available web tabs"),
            t("Open a web page in this profile and select some text."),
        ));
    } else if count > PAGE_SIZE {
        let next = if start + PAGE_SIZE < count {
            start + PAGE_SIZE
        } else {
            0
        };
        panel.rows.push(
            Row::new(
                t("Source tabs"),
                format!("{}–{} / {count}", start + 1, (start + PAGE_SIZE).min(count)),
            )
            .button(t("More tabs"), format!("page.{next}")),
        );
    }
    panel
}
