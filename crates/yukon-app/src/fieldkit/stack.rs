use std::collections::HashMap;

use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::AppCoordinator;
use yukon_state::omnibox::url::host_of;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{Action, BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::fieldkit::Card;
use yukon_ui::i18n::t;

const LIMIT: usize = 128;
const PAGE: usize = 24;

#[derive(Default)]
pub(super) struct State {
    decks: HashMap<(WindowId, ProfileId), Vec<Entry>>,
}

#[derive(Clone, PartialEq, Eq)]
struct Entry(TabId, u64);

fn available(tab: &Tab, window: &WindowId, profile: &ProfileId) -> bool {
    &tab.window_id == window
        && &tab.profile_id == profile
        && !tab.live.peek
        && !tab.is_incognito()
        && tab.live.security != SecurityState::Dangerous
        && safe_url(&tab.url)
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.decks.retain(|(_, p), _| !remove(p));
}

pub(super) fn observe(state: &mut State, browser: &BrowserState) {
    state.decks.retain(|(window, profile), entries| {
        entries.retain(|Entry(id, generation)| {
            browser.tabs.get(id).is_some_and(|tab| {
                tab.profile_generation == *generation
                    && &tab.window_id == window
                    && &tab.profile_id == profile
                    && !tab.is_incognito()
            })
        });
        !entries.is_empty() && browser.windows.contains_key(window)
    });
}

fn key(tab: &Tab) -> Entry {
    Entry(tab.id.clone(), tab.profile_generation)
}

fn token(tab: &Tab) -> String {
    format!("{}:{}", tab.profile_generation, tab.id)
}

fn title(tab: &Tab) -> String {
    let name = tab.own_title();
    if name.trim().is_empty() {
        host_of(&tab.url)
    } else {
        name.chars().take(120).collect()
    }
}

fn edit(deck: &mut Vec<Entry>, tabs: &[&Tab], action: &str) -> (Panel, Option<TabId>) {
    let mut panel = Panel::new(t(
        "Choose tabs to stack. Scroll over the cards to flip through them.",
    ));
    let find = |entry: &Entry| {
        tabs.iter()
            .find(|tab| tab.id == entry.0 && tab.profile_generation == entry.1)
            .copied()
    };
    deck.retain(|entry| find(entry).is_some());
    let (verb, value) = action.split_once(':').unwrap_or((action, ""));
    let (page, id) = value.split_once(':').unwrap_or((value, ""));
    let first = page
        .parse::<usize>()
        .ok()
        .filter(|i| *i < tabs.len() && i % PAGE == 0)
        .unwrap_or(0);
    let mut activate = None;
    match verb {
        "clear" => deck.clear(),
        "all" => {
            for tab in tabs {
                if deck.len() == LIMIT {
                    break;
                }
                if !deck.contains(&key(tab)) {
                    deck.push(key(tab))
                }
            }
        }
        "add" | "remove" | "view" => {
            if let Some(tab) = tabs.iter().find(|tab| token(tab) == id) {
                let entry = key(tab);
                match verb {
                    "add" if deck.len() < LIMIT && !deck.contains(&entry) => deck.push(entry),
                    "remove" => deck.retain(|item| item != &entry),
                    "view" if deck.contains(&entry) => activate = Some(tab.id.clone()),
                    _ => {}
                }
            } else {
                panel.message = t("That tab moved or closed. The stack has been updated.").into();
            }
        }
        _ => {}
    }
    if tabs.is_empty() {
        return (
            Panel::new(t("Open a website in this window to start stacking tabs.")),
            None,
        );
    }
    if deck.len() == LIMIT {
        panel.message = t("This stack holds up to 128 tabs. Remove a card to add another.").into();
    }
    panel.cards = deck
        .iter()
        .filter_map(find)
        .map(|tab| Card {
            title: title(tab),
            site: host_of(&tab.url),
            action: format!("view:{first}:{}", token(tab)),
            remove: format!("remove:{first}:{}", token(tab)),
        })
        .collect();
    let mut controls = Row::default();
    if deck.len() < tabs.len().min(LIMIT) {
        controls = controls.button(t("Stack all"), format!("all:{first}"));
    }
    if !deck.is_empty() {
        controls = controls.button(t("Unstack all"), format!("clear:{first}"));
    }
    if first > 0 {
        controls = controls.button(t("Previous"), format!("page:{}", first - PAGE));
    }
    if first + PAGE < tabs.len() {
        controls = controls.button(t("Next"), format!("page:{}", first + PAGE));
    }
    panel.rows.push(controls);
    for tab in tabs.iter().skip(first).take(PAGE) {
        let stacked = deck.contains(&key(tab));
        let mut row = Row::new(title(tab), host_of(&tab.url));
        if stacked {
            row = row.button(
                t("Remove from stack"),
                format!("remove:{first}:{}", token(tab)),
            );
        } else if deck.len() < LIMIT {
            row = row.button(t("Add to stack"), format!("add:{first}:{}", token(tab)));
        }
        panel.rows.push(row);
    }
    (panel, activate)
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
    let Some(owner) = browser
        .window(window.as_str())
        .filter(|w| &w.profile_id == profile)
    else {
        return Panel::default();
    };
    let tabs = owner
        .tab_ids
        .iter()
        .filter_map(|id| browser.tabs.get(id))
        .map(|tab| tab.as_ref())
        .filter(|tab| available(tab, window, profile))
        .collect::<Vec<_>>();
    let (panel, target) = {
        let mut state = app.fieldkit.stack.lock();
        let deck = state
            .decks
            .entry((window.clone(), profile.clone()))
            .or_default();
        edit(deck, &tabs, action)
    };
    if let Some(tab) = target {
        app.dispatch_quietly(Action::ActivateTab { tab });
    }
    panel
}

#[cfg(test)]
mod tests;
