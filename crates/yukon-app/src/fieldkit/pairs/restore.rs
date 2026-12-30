use yukon_state::tabs::Tab;
use yukon_state::{
    Action, ActionError, BrowserState, BrowserStore, NewTab, SplitId, TabId, WindowId,
};

use super::{
    Origin, Pair,
    pair::{Page, available, locked_sites, usable},
};

#[derive(Debug, PartialEq)]
struct Stamp {
    tab: TabId,
    navigation: u64,
    generation: u64,
    created: i64,
}

impl From<&Tab> for Stamp {
    fn from(tab: &Tab) -> Self {
        Self {
            tab: tab.id.clone(),
            navigation: tab.page.nav_seq,
            generation: tab.profile_generation,
            created: tab.created_at,
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    pub window: WindowId,
    tabs: [Option<Stamp>; 2],
    existing: Option<SplitId>,
    reverse: bool,
    flip: bool,
    proportions: Option<[f64; 2]>,
}

impl Plan {
    pub fn choose(state: &BrowserState, origin: &Origin, pair: &Pair) -> Option<Self> {
        let profile = &origin.profile;
        let owner = state.profiles.get(profile)?;
        if !pair.valid()
            || pair.blocked(&locked_sites(state, profile))
            || !super::current(state, origin)
            || pair.pages.iter().any(|page| {
                page.container
                    .as_ref()
                    .is_some_and(|id| owner.container(id).is_none())
            })
        {
            return None;
        }
        let mut present = [false; 2];
        let mut candidates = Vec::new();
        let windows = std::iter::once(state.windows.get(&origin.window)?)
            .chain(state.saved_windows().filter(|w| w.id != origin.window));
        for window in windows {
            let w = &window.id;
            if window.kind != yukon_state::windows::WindowKind::Main {
                continue;
            }
            let ready = available(state, w, profile);
            let mut tabs = [None, None];
            for id in &window.tab_ids {
                let Some(tab) = state.tabs.get(id) else {
                    continue;
                };
                if &tab.profile_id != profile
                    || tab.is_incognito()
                    || tab.live.peek
                    || tab.window_id != *w
                {
                    continue;
                }
                let Some(page) = Page::from_tab(tab) else {
                    continue;
                };
                let Some(i) = pair.pages.iter().position(|p| p == &page) else {
                    continue;
                };
                present[i] = true;
                if !ready || !usable(state, tab, profile) {
                    continue;
                }
                if let Some(split) = state.split_of(id.as_str()) {
                    if i != 0
                        || split.window_id != *w
                        || split.slots.len() != 2
                        || split.pane_count() != 2
                    {
                        continue;
                    }
                    let order = split.tab_ids();
                    let reverse = order[0] != *id;
                    let other = if reverse { &order[0] } else { &order[1] };
                    let Some(second) = state.tabs.get(other) else {
                        continue;
                    };
                    if second.window_id != *w
                        || !usable(state, second, profile)
                        || Page::from_tab(second).as_ref() != Some(&pair.pages[1])
                    {
                        continue;
                    }
                    return Some(Self {
                        window: w.clone(),
                        tabs: [
                            Some(Stamp::from(tab.as_ref())),
                            Some(Stamp::from(second.as_ref())),
                        ],
                        existing: Some(split.id.clone()),
                        reverse,
                        flip: split.orientation != pair.orientation,
                        proportions: Some([split.slots[0].size(), split.slots[1].size()]),
                    });
                }
                if tab.pin.is_none() && tabs[i].is_none() {
                    tabs[i] = Some(Stamp::from(tab.as_ref()));
                }
            }
            if ready {
                candidates.push(Self {
                    window: w.clone(),
                    tabs,
                    existing: None,
                    reverse: false,
                    flip: false,
                    proportions: None,
                });
            }
        }
        candidates.into_iter().find(|candidate| {
            if candidate.tabs.each_ref().map(Option::is_some) != present {
                return false;
            }
            let groups = candidate.tabs.each_ref().map(|t| {
                t.as_ref()
                    .and_then(|item| state.group_of(item.tab.as_str()))
                    .map(|g| &g.id)
            });
            !present.iter().all(|found| *found) || groups[0] == groups[1]
        })
    }

    pub fn restore_in_store(
        &self,
        store: &BrowserStore,
        origin: &Origin,
        pair: &Pair,
        guard: impl FnOnce(&BrowserState) -> bool,
    ) -> Result<(), ActionError> {
        let changed = ActionError::Invalid("saved pair changed");
        store.dispatch_batch_with(|tx| {
            let state = store.snapshot();
            if !guard(&state) || Self::choose(&state, origin, pair).as_ref() != Some(self) {
                return Err(changed);
            }
            let mut tabs = Vec::with_capacity(2);
            let group = self
                .tabs
                .iter()
                .flatten()
                .find_map(|stamp| state.group_of(stamp.tab.as_str()))
                .map(|group| group.id.clone());
            for (page, prior) in pair.pages.iter().zip(&self.tabs) {
                let id = match prior {
                    Some(stamp) => stamp.tab.clone(),
                    None => tx
                        .run_batch_action(Action::NewTab {
                            window: self.window.clone(),
                            tab: NewTab {
                                url: Some(page.url.clone()),
                                profile: Some(origin.profile.clone()),
                                require_profile: Some(origin.profile.clone()),
                                container: page.container.clone(),
                                group: group.clone(),
                                background: true,
                                ..NewTab::default()
                            },
                        })?
                        .tab
                        .clone()
                        .ok_or(ActionError::Invalid("missing page"))?,
                };
                tabs.push(id);
            }
            let first = tabs[0].clone();
            let split = match &self.existing {
                Some(id) => {
                    if self.reverse {
                        tx.run_batch_action(Action::ReverseSplit { split: id.clone() })?;
                    }
                    if self.flip {
                        tx.run_batch_action(Action::FlipSplit { split: id.clone() })?;
                    }
                    id.clone()
                }
                None => tx
                    .run_batch_action(Action::SplitTabs {
                        tabs,
                        orientation: pair.orientation,
                    })?
                    .split
                    .clone()
                    .ok_or(ActionError::Invalid("missing split"))?,
            };
            tx.run_batch_action(Action::ResizeSplit {
                split,
                sizes: pair.sizes.to_vec(),
            })?;
            tx.run_batch_action(Action::ActivateTab { tab: first })?;
            if self.window != origin.window {
                tx.run_batch_action(Action::FocusWindow {
                    window: self.window.clone(),
                })?;
            }
            Ok(())
        })?;
        Ok(())
    }
}
