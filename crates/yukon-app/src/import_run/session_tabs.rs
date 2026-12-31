mod continuity;
pub(super) use continuity::Session;

use super::*;

impl AppCoordinator {
    pub(crate) fn import_window(&self, profile: &ProfileId) -> Option<yukon_state::WindowId> {
        let state = self.store.snapshot();
        main_window_for(&state, profile).or_else(|| {
            self.dispatch_quietly(yukon_state::Action::OpenWindow {
                kind: yukon_state::windows::WindowKind::Main,
                profile: Some(profile.clone()),
                url: None,
                frame: None,
            })
            .and_then(|outcome| outcome.window)
        })
    }

    pub(super) fn import_session_windows(
        &self,
        session: &Session,
        summary: &mut yukon_ui::host_data::ImportedSession,
    ) -> usize {
        use std::collections::{BTreeMap, HashMap, VecDeque};
        use yukon_state::{Action, model::TabPin, windows::WindowKind};

        let Session {
            profile,
            tabs,
            groups,
        } = session;
        let state = self.shown_state();
        if profile.is_incognito()
            || !state.profiles.contains_key(profile)
            || Self::private_workspace_locked_in(&state, profile)
        {
            self.count_lost_tabs(tabs.len());
            return 0;
        }
        let shared = state.settings.share_tabs_across_windows;
        let mut selection = continuity::Selection::default();
        let metadata: std::collections::HashMap<_, _> = groups
            .iter()
            .map(|group| (group.id.as_str(), group))
            .collect();

        let imported = state
            .groups
            .values()
            .filter(|group| {
                &group.profile_id == profile
                    && !group.pinned
                    && state
                        .windows
                        .get(&group.window_id)
                        .is_some_and(|w| w.kind == WindowKind::Main && !w.profile_id.is_incognito())
                    && group
                        .tab_ids
                        .iter()
                        .all(|id| continuity::belongs_to_session(&state, profile, id))
            })
            .filter_map(|group| Some((group.chromium_group_id()?, group)))
            .collect::<std::collections::HashMap<_, _>>();
        let source_window = |tab: &ImportedTab| if shared { 0 } else { tab.window_index };
        let destination = |tab: &ImportedTab| {
            let group = imported.get(tab.group_id.as_deref()?)?;
            (!tab.pinned).then_some(&group.window_id)
        };
        let mut targets = std::collections::HashMap::new();
        for tab in tabs {
            if let Some(window) = destination(tab) {
                targets.entry(source_window(tab)).or_insert(window);
            }
        }
        let membership: HashMap<_, _> = imported
            .iter()
            .flat_map(|(id, group)| group.tab_ids.iter().map(move |tab| (tab, *id)))
            .collect();
        let mut existing = HashMap::<_, VecDeque<_>>::new();
        let mut pins = HashMap::new();
        let pinned = yukon_state::groups::pinned_group_members(&state.groups);
        for window in state
            .saved_windows()
            .filter(|w| w.kind == WindowKind::Main && !w.profile_id.is_incognito())
        {
            for id in &window.tab_ids {
                if !continuity::belongs_to_session(&state, profile, id) {
                    continue;
                }
                let tab = &state.tabs[id];
                if tab.pin.is_some() || pinned.contains(id) {
                    pins.entry(tab.url.as_str()).or_insert(tab);
                } else {
                    existing
                        .entry((tab.url.as_str(), membership.get(id).copied()))
                        .or_default()
                        .push_back(tab);
                }
            }
        }
        let mut seen_pins = HashSet::new();
        let mut selected_pins = HashMap::new();
        let mut pending = Vec::new();
        for tab in tabs {
            if !crate::fieldkit::safe_url(&tab.url) {
                summary.omitted += 1;
                continue;
            }
            let index = source_window(tab);
            let matched = if tab.pinned {
                if !seen_pins.insert(tab.url.as_str()) {
                    if tab.active {
                        selected_pins.insert(index, tab);
                    }
                    continue;
                }
                pins.get(tab.url.as_str()).copied()
            } else {
                let key = tab
                    .group_id
                    .as_deref()
                    .filter(|id| metadata.contains_key(id) || imported.contains_key(id));
                existing
                    .get_mut(&(tab.url.as_str(), key))
                    .and_then(VecDeque::pop_front)
            };
            if let Some(found) = matched {
                summary.reused += 1;
                selection.record(
                    tab,
                    &found.id,
                    &found.window_id,
                    profile,
                    continuity::can_focus(&state, &found.id),
                );
                if !tab.pinned {
                    targets.entry(index).or_insert(&found.window_id);
                }
            } else {
                pending.push((index, tab));
            }
        }
        let mut windows = BTreeMap::<_, Vec<_>>::new();
        for (index, tab) in pending {
            let target = destination(tab).or_else(|| targets.get(&index).copied());
            windows.entry((index, target)).or_default().push(tab);
        }

        let mut total = 0;
        let mut first = main_window_for(&state, profile).filter(|window| {
            !targets.values().any(|target| *target == window)
                && state
                    .windows
                    .get(window)
                    .is_some_and(|w| w.profile_id == *profile)
                && self.private_lock(window).is_none()
                && !self.holds_window(window)
        });
        for ((index, target), source) in windows {
            let (window, blank) = if let Some(window) = target.cloned().or_else(|| first.take()) {
                (window, None)
            } else {
                let Some(outcome) = self.dispatch_quietly(Action::OpenWindow {
                    kind: WindowKind::Main,
                    profile: Some(profile.clone()),
                    url: None,
                    frame: None,
                }) else {
                    self.count_lost_tabs(source.len());
                    continue;
                };
                let Some(window) = outcome.window else {
                    self.count_lost_tabs(source.len());
                    continue;
                };
                (window, outcome.tab)
            };
            let mirrored_pin = selected_pins.get(&index).and_then(|pin| {
                let snapshot = self.shown_state();
                snapshot
                    .windows
                    .get(&window)?
                    .tab_ids
                    .iter()
                    .find(|id| {
                        snapshot.tabs.get(*id).is_some_and(|tab| {
                            &tab.profile_id == profile
                                && tab.is_pinned()
                                && tab.url == pin.url
                                && continuity::belongs_to_session(&snapshot, profile, id)
                                && continuity::can_focus(&snapshot, id)
                        })
                    })
                    .cloned()
            });
            if let (Some(pin), Some(id)) = (selected_pins.get(&index), &mirrored_pin) {
                selection.record(pin, id, &window, profile, true);
            }
            let incoming: Vec<_> = source
                .iter()
                .map(|t| IncomingTab::from_tab(t, t.pinned.then_some(TabPin::TILE)))
                .collect();
            let made = self.insert_import_tabs(
                profile,
                window.clone(),
                incoming
                    .iter()
                    .enumerate()
                    .map(|(index, tab)| (index, tab, false))
                    .collect(),
                groups.is_empty().then_some(("Imported", false)),
                None,
                |_, _| Ok(()),
            );
            total += made.len();
            let mut members = std::collections::BTreeMap::<_, Vec<_>>::new();
            for (index, tab) in &made {
                let original = source[*index];
                selection.record(original, tab, &window, profile, true);
                if !original.pinned
                    && let Some(id) = original.group_id.as_deref()
                {
                    members
                        .entry((original.window_index, id))
                        .or_default()
                        .push(tab.clone());
                }
            }
            for ((_, id), tabs) in members {
                if let Some(group) = imported.get(id) {
                    self.dispatch_quietly(Action::AddToGroup {
                        group: group.id.clone(),
                        tabs,
                    });
                } else if let Some(group) = metadata.get(id) {
                    self.restore_chromium_group(group, tabs);
                }
            }
            if let Some(blank) = blank {
                let selected = made.iter().find(|(index, _)| source[*index].active);
                if let Some(tab) = mirrored_pin
                    .as_ref()
                    .or_else(|| selected.or_else(|| made.first()).map(|(_, tab)| tab))
                {
                    self.dispatch_quietly(Action::ActivateTab { tab: tab.clone() });
                    self.dispatch_quietly(Action::ForgetTabs { tabs: vec![blank] });
                }
            }
        }
        selection.merge(summary);
        total
    }

    fn restore_chromium_group(&self, source: &ImportedTabGroup, tabs: Vec<yukon_state::TabId>) {
        if let Some(group) = self
            .dispatch_quietly(yukon_state::Action::GroupTabs {
                tabs,
                name: source.title.clone(),
                pinned: false,
            })
            .and_then(|outcome| outcome.group)
        {
            self.dispatch_quietly(yukon_state::Action::UpdateGroup {
                group,
                patch: yukon_state::GroupPatch {
                    chromium_group_id: Some(source.id.clone()),
                    color: yukon_state::groups::GroupColor::from_key(&source.color).map(Some),
                    collapsed: Some(source.collapsed),
                    ..yukon_state::GroupPatch::default()
                },
            });
        }
    }

    pub(super) fn import_tabs(&self, profile: &ProfileId, tabs: &[ImportedTab]) -> usize {
        let (pinned, open): (Vec<&ImportedTab>, Vec<&ImportedTab>) =
            tabs.iter().partition(|t| t.pinned);
        let incoming = |list: Vec<&ImportedTab>, pin: Option<yukon_state::model::TabPin>| {
            list.into_iter()
                .map(|t| IncomingTab::from_tab(t, pin.clone()))
                .collect::<Vec<_>>()
        };
        let mut count = self
            .import_tab_list(
                profile,
                &incoming(pinned, Some(yukon_state::model::TabPin::TILE)),
                None,
                false,
            )
            .len();
        count += self
            .import_tab_list(profile, &incoming(open, None), Some("Imported"), false)
            .len();
        count
    }
}
