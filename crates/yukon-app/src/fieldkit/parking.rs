use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use yukon_state::closed::{ClosedEntry, ClosedTab};
use yukon_state::store::now_ms;
use yukon_state::tab_use::KeptOpen;
use yukon_state::tabs::Tab;
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, IdGen, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::AppCoordinator;
use crate::webkit::page;

pub(super) mod snooze;
#[cfg(test)]
mod tests;

const KEY: &str = "yukonTabParking";
const MAX_TABS: usize = 256;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const PAGE: usize = 10;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shelf {
    version: u8,
    entries: Vec<Parked>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Parked {
    owner_created_at: i64,
    closed: ClosedTab,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wake: Option<snooze::Wake>,
    before: Option<TabId>,
    after: Option<TabId>,
}

impl Parked {
    fn owned_by(&self, state: &BrowserState, profile: &ProfileId) -> bool {
        !profile.is_incognito()
            && &self.closed.tab.profile_id == profile
            && state
                .profile(profile.as_str())
                .is_some_and(|p| p.created_at == self.owner_created_at)
    }
}

impl Shelf {
    fn load(state: &BrowserState) -> Option<Self> {
        let Some(doc) = state.persisted.extra.get(KEY) else {
            return Some(Self {
                version: 1,
                entries: Vec::new(),
            });
        };
        if doc.get("entries")?.as_array()?.len() > MAX_TABS
            || serde_json::to_vec(doc).ok()?.len() > MAX_BYTES
        {
            return None;
        }
        let shelf = Self::deserialize(doc).ok()?;
        (shelf.version == 1).then_some(shelf)
    }

    fn take(
        &mut self,
        state: &BrowserState,
        profile: &ProfileId,
        token: &str,
    ) -> Option<ClosedTab> {
        let at = self
            .entries
            .iter()
            .position(|e| e.owned_by(state, profile) && e.closed.id.as_str() == token)?;
        let window = self.entries[at].closed.window_id.clone();
        if !in_scope(state, &window, profile) {
            return Some(self.entries.remove(at).closed);
        }
        let same_strip =
            |item: &Parked| item.closed.window_id == window && item.owned_by(state, profile);
        let mut order = state
            .view_tabs(window.as_str(), Some(profile))
            .iter()
            .filter(|t| !t.is_incognito())
            .map(|t| t.id.clone())
            .collect::<Vec<_>>();
        for item in self.entries.iter().rev().filter(|e| same_strip(e)) {
            let id = item.closed.tab_id.clone()?;
            if state.tabs.contains_key(&id) {
                return None;
            }
            let position = |t: &TabId| order.iter().position(|row| row == t);
            let index = item
                .after
                .as_ref()
                .and_then(position)
                .or_else(|| item.before.as_ref().and_then(position).map(|i| i + 1))
                .or(item.closed.profile_index)
                .unwrap_or(item.closed.index);
            order.insert(index.min(order.len()), id);
        }
        let mut chosen = self.entries.remove(at).closed;
        for item in self.entries.iter_mut().filter(|e| same_strip(e)) {
            let index = order
                .iter()
                .position(|t| Some(t) == item.closed.tab_id.as_ref())?;
            order.remove(index);
            item.before = index.checked_sub(1).map(|i| order[i].clone());
            item.after = order.get(index).cloned();
            item.closed.profile_index = Some(index);
        }
        let index = order
            .iter()
            .position(|t| Some(t) == chosen.tab_id.as_ref())?;
        let visible = state.view_tabs(window.as_str(), Some(profile));
        let position = |t: &TabId| visible.iter().position(|tab| &tab.id == t);
        chosen.profile_index = order
            .get(index + 1)
            .and_then(position)
            .or_else(|| order[..index].last().and_then(position).map(|i| i + 1))
            .or(Some(index));
        Some(chosen)
    }

    fn save(&self, state: &mut BrowserState) -> Option<()> {
        if self.entries.is_empty() {
            Arc::make_mut(&mut state.persisted).extra.remove(KEY);
        } else {
            if self.entries.len() > MAX_TABS || serde_json::to_vec(self).ok()?.len() > MAX_BYTES {
                return None;
            }
            let doc = serde_json::to_value(self).ok()?;
            Arc::make_mut(&mut state.persisted)
                .extra
                .insert(KEY.into(), doc);
        }
        Some(())
    }
}

pub(super) fn prune(app: &AppCoordinator) {
    app.store.edit(|state| {
        let mut shelf = Shelf::load(state)?;
        let was = shelf.entries.len();
        shelf
            .entries
            .retain(|e| e.owned_by(state, &e.closed.tab.profile_id));
        if shelf.entries.len() == was {
            return None;
        }
        let mut next = state.clone();
        shelf.save(&mut next)?;
        Some((next, ()))
    });
}

fn in_scope(state: &BrowserState, window: &WindowId, profile: &ProfileId) -> bool {
    !profile.is_incognito()
        && state.profiles.contains_key(profile)
        && state
            .window(window.as_str())
            .is_some_and(|w| w.kind == WindowKind::Main && &w.profile_id == profile)
}

fn eligible(state: &BrowserState, window: &WindowId, profile: &ProfileId, tab: &Tab) -> bool {
    in_scope(state, window, profile)
        && &tab.window_id == window
        && &tab.profile_id == profile
        && !tab.is_incognito()
        && !AppCoordinator::private_tab_locked_in(state, &tab.id)
        && !tab.is_pinned()
        && !state.in_pinned_container(tab.id.as_str())
        && !state.tab_is_active_or_peek(window.as_str(), &tab.id)
        && state.split_of(tab.id.as_str()).is_none()
        && !yukon_state::tab_use::page_in_use(state, tab)
        && !tab.live.loading
        && !tab.live.peek
        && !tab.live.fullscreen
        && tab.live.prompts.is_empty()
        && tab.live_item.is_none()
        && tab.live.account.is_none()
        && tab.saved_url() == tab.url
        && safe_url(&tab.url)
}

fn key(tab: &Tab) -> String {
    let mut hash = Sha256::new();
    hash.update(tab.id.as_str());
    hash.update([0]);
    hash.update(tab.profile_generation.to_le_bytes());
    hash.update(tab.page.nav_seq.to_le_bytes());
    hash.update(&tab.url);
    format!("{:x}", hash.finalize())
}

fn parked(state: &BrowserState, tab: &Tab, ids: &IdGen, now: i64) -> Option<BrowserState> {
    parked_until(state, tab, ids, now, None)
}

fn parked_until(
    state: &BrowserState,
    tab: &Tab,
    ids: &IdGen,
    now: i64,
    wake: Option<snooze::Wake>,
) -> Option<BrowserState> {
    let mut shelf = Shelf::load(state)?;
    let tabs = state.view_tabs(tab.window_id.as_str(), Some(&tab.profile_id));
    let at = tabs.iter().position(|t| t.id == tab.id)?;
    let close = KeptOpen::of(state).close_if_all_idle(std::slice::from_ref(&tab.id))?;
    let (mut next, _) = state.reduce(close, now, ids).ok()?;
    let ClosedEntry::Tab(record) = next.closed.newest(
        |entry| matches!(entry, ClosedEntry::Tab(row) if row.tab_id.as_ref() == Some(&tab.id)),
    )?
    else {
        return None;
    };
    let closed = record.clone();
    if next.tabs.contains_key(&tab.id)
        || next.tabs.len() + 1 != state.tabs.len()
        || closed.window_id != tab.window_id
        || next.active_tab(tab.window_id.as_str()).map(|t| &t.id)
            != state.active_tab(tab.window_id.as_str()).map(|t| &t.id)
        || closed.tab.url != tab.url
        || closed.tab.profile_id != tab.profile_id
        || closed.tab.container_id != tab.container_id
        || closed.tab.pin.is_some()
        || closed.pinned_tile
        || closed.small
    {
        return None;
    }
    next.closed = state.closed.clone();
    shelf.entries.push(Parked {
        owner_created_at: state.profile(tab.profile_id.as_str())?.created_at,
        closed,
        wake,
        before: tabs[..at]
            .iter()
            .rev()
            .find(|t| !t.is_incognito())
            .map(|t| t.id.clone()),
        after: tabs[at + 1..]
            .iter()
            .find(|t| !t.is_incognito())
            .map(|t| t.id.clone()),
    });
    shelf.save(&mut next)?;
    Some(next)
}

fn unload(app: &AppCoordinator, tab: &Tab) -> Option<()> {
    if app.webkit_page_holds(&tab.id).is_some() {
        return None;
    }
    if app.is_webkit_page(&tab.id) {
        let (profile, origin) = app.webkit_page_profile(&tab.id)?;
        let (_, current) = page::committed_document(&tab.id)?;
        return (app.engine_tab(&tab.id).is_none()
            && current == origin
            && !page::is_held_in_fullscreen(&tab.id)
            && page::profile_of(&tab.id).as_ref() == Some(&profile))
        .then_some(());
    }
    let Some(target) = app.engine_tab(&tab.id) else {
        return tab.page.is_asleep().then_some(());
    };
    let engine = app.engine()?;
    let owner = app.engine_profile(&tab.profile_id)?;
    let profile = engine.profile_info(owner).ok()?;
    let info = engine.tab_info(target).ok()?;
    if profile.off_the_record
        || profile.destroyed
        || info.profile != Some(owner)
        || info.closed
        || info.temporary
        || info.audible
        || info.loading
        || info.has_dev_tools
        || info.asks_before_leaving
        || info.fullscreen == Some(true)
        || !info.committed_url.is_empty() && info.committed_url != tab.url
        || !info.url.is_empty() && info.url != tab.url
    {
        return None;
    }
    engine
        .sleep_if_hidden(target, 0.0)
        .ok()?
        .is_empty()
        .then_some(())
}

fn park(app: &AppCoordinator, window: &WindowId, profile: &ProfileId, token: &str) -> Option<()> {
    let state = app.store.snapshot();
    let tab = state
        .view_tabs(window.as_str(), Some(profile))
        .into_iter()
        .find(|tab| key(tab) == token && eligible(&state, window, profile, tab))?;
    if app.tab_in_use(tab) || app.shown_family(&state).contains(&tab.id) {
        return None;
    }
    let next = parked(&state, tab, app.store.ids(), now_ms())?;
    if !Arc::ptr_eq(&state, &app.store.snapshot()) {
        return None;
    }
    unload(app, tab)?;
    app.store
        .edit(|base| std::ptr::eq(base, state.as_ref()).then(|| (next.clone(), ())))?;
    app.schedule_memory_trim();
    Some(())
}

fn restored(
    state: &BrowserState,
    window: &WindowId,
    profile: &ProfileId,
    token: &str,
    ids: &IdGen,
    now: i64,
) -> Option<BrowserState> {
    restore_entry(state, window, profile, token, ids, now, false)
}

fn restore_entry(
    state: &BrowserState,
    window: &WindowId,
    profile: &ProfileId,
    token: &str,
    ids: &IdGen,
    now: i64,
    background: bool,
) -> Option<BrowserState> {
    if !in_scope(state, window, profile) {
        return None;
    }
    let mut shelf = Shelf::load(state)?;
    let mut closed = shelf.take(state, profile, token)?;
    let snapshot = &closed.tab;
    if !safe_url(&snapshot.url)
        || snapshot.pin.is_some()
        || closed.small
        || closed.pinned_tile
        || snapshot
            .container_id
            .as_ref()
            .is_some_and(|id| state.profiles[profile].container(id).is_none())
        || state
            .closed
            .newest(|entry| entry.id() == &closed.id)
            .is_some()
    {
        return None;
    }
    if !in_scope(state, &closed.window_id, profile) {
        closed.window_id = window.clone();
        closed.group = None;
    }
    let dest = closed.window_id.clone();
    if let Some(info) = &closed.group
        && (info.pinned
            || state
                .groups
                .get(&info.id)
                .is_some_and(|g| g.window_id != dest || &g.profile_id != profile || g.pinned))
    {
        closed.group = None;
    }
    let old = closed.tab_id.clone()?;
    let (mut next, new_id) = if background {
        snooze::background_tab(state, &closed, ids, now)?
    } else {
        let mut staged = state.clone();
        Arc::make_mut(&mut staged.closed).push_tabs([closed.clone()]);
        let (next, _) = staged
            .reduce(
                Action::RestoreClosed {
                    id: closed.id,
                    window: Some(dest.clone()),
                },
                now,
                ids,
            )
            .ok()?;
        let new_id = next.active_tab(dest.as_str())?.id.clone();
        (next, new_id)
    };
    let new = next.tabs.get(&new_id)?;
    if new.is_incognito()
        || &new.profile_id != profile
        || new.url != snapshot.url
        || new.container_id != snapshot.container_id
        || state.tabs.contains_key(&new.id)
        || next.tabs.len() != state.tabs.len() + 1
    {
        return None;
    }
    for e in shelf
        .entries
        .iter_mut()
        .filter(|e| e.owned_by(state, profile))
    {
        for anchor in [&mut e.before, &mut e.after] {
            if anchor.as_ref() == Some(&old) {
                *anchor = Some(new.id.clone());
            }
        }
    }
    next.closed = state.closed.clone();
    shelf.save(&mut next)?;
    Some(next)
}

fn section(panel: &mut Panel, heading: &str, name: &str, page: usize, total: usize) -> usize {
    let last = total.saturating_sub(1) / PAGE;
    let current = page.min(last);
    let mut row = Row::new(heading, total.to_string()).section();
    if current > 0 {
        row = row.button(t("Previous"), format!("{name}:{}", current - 1));
    }
    if current < last {
        row = row.button(t("Next"), format!("{name}:{}", current + 1));
    }
    panel.rows.push(row);
    current * PAGE
}

fn list(
    state: &BrowserState,
    window: &WindowId,
    profile: &ProfileId,
    message: &str,
    saved: usize,
    open: usize,
) -> Panel {
    if !in_scope(state, window, profile) {
        return Panel::new(t("Tab parking is unavailable here."));
    }
    let Some(shelf) = Shelf::load(state) else {
        return Panel::new(t("Could not read the parking shelf."));
    };
    let mut panel = Panel::new(message);
    let parked = shelf
        .entries
        .iter()
        .rev()
        .filter(|e| e.wake.is_none() && e.owned_by(state, profile))
        .collect::<Vec<_>>();
    let from = section(&mut panel, t("Parked tabs"), "saved", saved, parked.len());
    for item in parked.into_iter().skip(from).take(PAGE) {
        let tab = &item.closed.tab;
        let title = tab.custom_title.as_deref().unwrap_or(&tab.title);
        panel.rows.push(
            Row::new(
                if title.is_empty() {
                    t("Parked tab")
                } else {
                    title
                },
                &tab.url,
            )
            .parked()
            .button(t("Restore"), format!("restore:{}", item.closed.id)),
        );
    }
    let tabs = state
        .view_tabs(window.as_str(), Some(profile))
        .into_iter()
        .filter(|tab| eligible(state, window, profile, tab))
        .collect::<Vec<_>>();
    let from = section(&mut panel, t("Available to park"), "open", open, tabs.len());
    for tab in tabs.into_iter().skip(from).take(PAGE) {
        panel.rows.push(
            Row::new(tab.display_title(), &tab.url).button(t("Park"), format!("park:{}", key(tab))),
        );
    }
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let mut saved = 0;
    let mut open = 0;
    let message = match action.split_once(':') {
        Some(("park", token)) => {
            if park(app, window, profile, token).is_some() {
                t("Tab parked. Restore it to reload the page.")
            } else {
                t("Tab kept open. Check for unsaved work or activity.")
            }
        }
        Some(("restore", token)) => {
            if app
                .store
                .edit(|state| {
                    let next = restored(state, window, profile, token, app.store.ids(), now_ms())?;
                    Some((next, ()))
                })
                .is_some()
            {
                t("Tab restored.")
            } else {
                t("Could not restore this tab. It is still parked.")
            }
        }
        page => {
            match page {
                Some(("saved", index)) => saved = index.parse().unwrap_or(0),
                Some(("open", index)) => open = index.parse().unwrap_or(0),
                _ => {}
            }
            t("Park a background tab to free memory. Restoring it reloads the page.")
        }
    };
    list(&app.store.snapshot(), window, profile, message, saved, open)
}
