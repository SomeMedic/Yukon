use super::*;
use yukon_state::{Action, BrowserState, TabId, WindowId, windows::WindowKind};
use yukon_ui::host_data::{ImportTarget, ImportedSession};

pub(in crate::import_run) struct Session {
    pub(super) profile: ProfileId,
    pub(super) tabs: Vec<ImportedTab>,
    pub(super) groups: Vec<ImportedTabGroup>,
}

impl Session {
    pub(in crate::import_run) fn new(
        profile: ProfileId,
        mut tabs: Vec<ImportedTab>,
        mut groups: Vec<ImportedTabGroup>,
        plan: &ImportPlan,
    ) -> Self {
        if family(plan) == Family::Firefox {
            let prefix = format!("{}:", plan.source_id);
            for group in &mut groups {
                group.id.insert_str(0, &prefix);
            }
            for id in tabs.iter_mut().filter_map(|tab| tab.group_id.as_mut()) {
                id.insert_str(0, &prefix);
            }
        }
        Self {
            profile,
            tabs,
            groups,
        }
    }
}

#[derive(Default)]
pub(super) struct Selection {
    windows: HashSet<WindowId>,
    best: Option<(bool, f64, ImportTarget)>,
}

impl Selection {
    pub(super) fn record(
        &mut self,
        tab: &ImportedTab,
        id: &TabId,
        window: &WindowId,
        profile: &ProfileId,
        can_focus: bool,
    ) {
        self.windows.insert(window.clone());
        if !can_focus {
            return;
        }
        let time = tab
            .last_active
            .filter(|n| n.is_finite())
            .unwrap_or_default();
        if self
            .best
            .as_ref()
            .is_none_or(|(chosen, when, _)| (tab.active, time) > (*chosen, *when))
        {
            self.best = Some((
                tab.active,
                time,
                ImportTarget {
                    profile: profile.clone(),
                    window: window.clone(),
                    tab: id.clone(),
                },
            ));
        }
    }

    pub(super) fn merge(self, summary: &mut ImportedSession) {
        summary.windows += self.windows.len();
        if summary.resume.is_none() {
            summary.resume = self.best.map(|(_, _, target)| target);
        }
    }
}

pub(super) fn can_focus(state: &BrowserState, id: &TabId) -> bool {
    let safe = |id: &TabId| {
        state
            .tabs
            .get(id)
            .is_some_and(|tab| tab.live.security != yukon_state::tabs::SecurityState::Dangerous)
    };
    safe(id)
        && state
            .split_of(id.as_str())
            .is_none_or(|split| split.tab_ids().iter().all(safe))
        && yukon_state::pin_share::holder_of(state, id).is_none_or(|owner| safe(&owner.id))
}

pub(super) fn belongs_to_session(state: &BrowserState, profile: &ProfileId, id: &TabId) -> bool {
    let Some(tab) = state.tabs.get(id) else {
        return false;
    };
    let accessible = |id: &TabId| !AppCoordinator::private_tab_locked_in(state, id);
    &tab.profile_id == profile
        && !tab.is_incognito()
        && !tab.live.peek
        && tab.live.account.is_none()
        && tab.container_id.is_none()
        && accessible(id)
        && state
            .split_of(id.as_str())
            .is_none_or(|split| split.tab_ids().iter().all(accessible))
        && yukon_state::pin_share::holder_of(state, id)
            .is_none_or(|owner| &owner.profile_id == profile && accessible(&owner.id))
}

impl AppCoordinator {
    pub(crate) fn resume_imported_session(&self, run: u64) -> bool {
        let Some(target) = self
            .import_progress()
            .filter(|progress| progress.finished && progress.run == run)
            .and_then(|progress| progress.session.resume)
        else {
            return false;
        };
        let window = target.window;
        if self.private_lock(&window).is_some() || self.holds_window(&window) {
            return false;
        }
        let valid = |state: &BrowserState| {
            !self.curtain_active()
                && state.windows.get(&window).is_some_and(|w| {
                    w.kind == WindowKind::Main
                        && !w.profile_id.is_incognito()
                        && w.tab_ids.contains(&target.tab)
                })
                && state.tabs.get(&target.tab).is_some_and(|tab| {
                    tab.window_id == window && crate::fieldkit::safe_url(&tab.url)
                })
                && belongs_to_session(state, &target.profile, &target.tab)
                && can_focus(state, &target.tab)
        };
        if self
            .dispatch_quietly_if(
                Action::ActivateTab {
                    tab: target.tab.clone(),
                },
                valid,
            )
            .is_none()
        {
            return false;
        }
        if self
            .dispatch_quietly_if(
                Action::FocusWindow {
                    window: window.clone(),
                },
                |state| valid(state) && state.windows[&window].active_tab() == Some(&target.tab),
            )
            .is_none()
        {
            return false;
        }
        self.effect(crate::coordinator::ShellEffect::FocusWindow { window });
        self.mark_dirty();
        true
    }
}
