use std::sync::Arc;

use serde_json::{Map, Value};
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::fieldkit::LockScope;

use crate::coordinator::AppCoordinator;

pub(super) const KEY: &str = "yukonPrivateLocksV1";

fn still_present(state: &BrowserState, key: &str) -> bool {
    let mut parts = key.splitn(3, ':');
    let kind = parts.next();
    let created = parts.next().and_then(|value| value.parse::<i64>().ok());
    match (kind, created, parts.next()) {
        (Some("w"), Some(time), Some(id)) => state
            .profile(id)
            .is_some_and(|profile| profile.created_at == time),
        (Some("t"), Some(time), Some(id)) => {
            state.tab(id).is_some_and(|tab| tab.created_at == time)
        }
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub scope: LockScope,
    key: String,
}

impl Target {
    pub(super) fn workspace(state: &BrowserState, profile: &ProfileId) -> Option<Self> {
        if profile.is_incognito() {
            return None;
        }
        let created = state.profiles.get(profile)?.created_at;
        Some(Self {
            scope: LockScope::Workspace,
            key: format!("w:{created}:{profile}"),
        })
    }

    pub(super) fn tab(state: &BrowserState, id: &TabId) -> Option<Self> {
        let tab = state.tabs.get(id)?;
        if tab.is_incognito() {
            return None;
        }
        Some(Self {
            scope: LockScope::Tab,
            key: format!("t:{}:{id}", tab.created_at),
        })
    }

    fn locked(&self, ledger: &Value) -> bool {
        ledger
            .as_object()
            .is_none_or(|entries| entries.contains_key(&self.key))
    }

    pub(super) fn visible(state: &BrowserState, window: &WindowId) -> Option<Self> {
        let ledger = state.persisted.extra.get(KEY)?;
        let owner = &state.windows.get(window)?.profile_id;
        if let Some(target) = Self::workspace(state, owner).filter(|target| target.locked(ledger)) {
            return Some(target);
        }
        let lock_for = |id: &TabId| {
            let tab = state.tabs.get(id)?;
            Self::workspace(state, &tab.profile_id)
                .filter(|target| target.locked(ledger))
                .or_else(|| Self::tab(state, id).filter(|target| target.locked(ledger)))
        };
        if let Some(target) = state
            .shown_peek(window.as_str())
            .and_then(|peek| lock_for(&peek.tab_id))
        {
            return Some(target);
        }
        let active = state.active_tab(window.as_str())?;
        lock_for(&active.id).or_else(|| {
            state
                .split_of(active.id.as_str())?
                .tab_ids()
                .iter()
                .find_map(lock_for)
        })
    }

    pub(super) fn change(&self, state: &BrowserState, lock: bool) -> Option<BrowserState> {
        let mut next = state.clone();
        let data = &mut Arc::make_mut(&mut next.persisted).extra;
        if lock {
            let entries = data
                .entry(KEY)
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()?;
            entries.retain(|key, _| still_present(state, key));
            if entries
                .insert(self.key.clone(), Value::Bool(true))
                .is_some()
            {
                return None;
            }
        } else {
            if let Some(entries) = data.get_mut(KEY)?.as_object_mut() {
                entries.remove(&self.key)?;
                if !entries.is_empty() {
                    return Some(next);
                }
            }
            data.remove(KEY);
        }
        Some(next)
    }
}

pub(in crate::fieldkit) fn protect_tab_details(state: Arc<BrowserState>) -> Arc<BrowserState> {
    if !state.persisted.extra.contains_key(KEY) {
        return state;
    }
    let mut visible = Arc::clone(&state);
    for id in state
        .tabs
        .keys()
        .filter(|id| AppCoordinator::private_tab_locked_in(&state, id))
    {
        let tabs = Arc::make_mut(&mut Arc::make_mut(&mut visible).tabs);
        let Some(tab) = tabs.get_mut(id) else {
            continue;
        };
        let tab = Arc::make_mut(tab);
        tab.title = yukon_ui::i18n::t("Tab locked").into();
        tab.url.clear();
        tab.custom_title = None;
        tab.custom_icon = None;
        tab.tile_letters = None;
        tab.favicon = None;
        tab.pinned_url = None;
        tab.pinned_favicon = None;
        tab.page = Default::default();
        tab.live = Default::default();
    }
    visible
}

impl AppCoordinator {
    pub(crate) fn private_lock(&self, window: &WindowId) -> Option<LockScope> {
        Target::visible(&self.store().snapshot(), window).map(|target| target.scope)
    }

    pub(crate) fn private_workspace_locked_in(state: &BrowserState, profile: &ProfileId) -> bool {
        state.persisted.extra.get(KEY).is_some_and(|ledger| {
            Target::workspace(state, profile).is_some_and(|target| target.locked(ledger))
        })
    }

    pub(crate) fn private_tab_locked_in(state: &BrowserState, id: &TabId) -> bool {
        state.persisted.extra.get(KEY).is_some_and(|ledger| {
            state
                .tabs
                .get(id)
                .is_some_and(|tab| Self::private_workspace_locked_in(state, &tab.profile_id))
                || Target::tab(state, id).is_some_and(|target| target.locked(ledger))
        })
    }

    pub(crate) fn private_tab_locked(&self, id: &TabId) -> bool {
        Self::private_tab_locked_in(&self.store().snapshot(), id)
    }

    pub(crate) fn has_private_locks(&self) -> bool {
        let state = self.store().snapshot();
        state.persisted.extra.get(KEY).is_some_and(|ledger| {
            ledger
                .as_object()
                .is_none_or(|entries| entries.keys().any(|key| still_present(&state, key)))
        })
    }
}
