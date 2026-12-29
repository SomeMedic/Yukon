use super::*;
use crate::control_scope::ControlScope;
use crate::tab_lifecycle::tests::World;
use yukon_state::model::TabPin;
use yukon_state::persistence::session::{LoadOptions, session_from_doc};
use yukon_sync::adapters::{settings::extract_values, tabs::device_tabs_value};

fn order(state: &BrowserState, window: &WindowId, profile: &ProfileId) -> Vec<String> {
    state
        .view_tabs(window.as_str(), Some(profile))
        .iter()
        .map(|t| t.url.clone())
        .collect()
}

fn reopened(state: &BrowserState) -> BrowserState {
    let (data, _) = session_from_doc(
        serde_json::from_str(&state.session_json()).unwrap(),
        LoadOptions::default(),
    );
    BrowserState::from_session(data, 42)
}

#[test]
fn engine_veto_leaves_tab_and_shelf_intact_and_success_releases_page() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let base = app.store.snapshot();
    let tab = &base.tabs[&world.hidden[0]];
    let (window, profile) = (&tab.window_id, &tab.profile_id);
    let token = key(tab);
    let target = world.engine_tab(&tab.id);
    for reason in [1, 2, 7, 26, 27, 100, 101, 102, 103, 104, 999] {
        world.engine.set_soft_keeps(target, vec![reason]);
        assert!(park(app, window, profile, &token).is_none());
        let state = app.store.snapshot();
        assert!(state.tabs.contains_key(&tab.id));
        assert!(!state.persisted.extra.contains_key(KEY));
        assert_eq!(world.engine_tab(&tab.id), target);
    }
    world.engine.set_soft_keeps(target, vec![]);
    app.webkit_typed_in(&tab.id);
    assert!(park(app, window, profile, &token).is_none());
    app.webkit_typing_left(&tab.id);
    park(app, window, profile, &token).expect("safe background tab");
    world.pump();
    let after = app.store.snapshot();
    assert!(!after.tabs.contains_key(&tab.id));
    assert!(app.engine_tab(&tab.id).is_none());
    assert_eq!(after.active_tab(window.as_str()).unwrap().id, world.front);
    assert_eq!(after.closed.tabs.len(), base.closed.tabs.len());
    assert_eq!(Shelf::load(&after).unwrap().entries.len(), 1);
    assert!(park(app, window, profile, &token).is_none());
}

#[test]
fn local_session_keeps_shelf_out_of_settings_profiles_and_cloud_tabs() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let state = world.app.store.snapshot();
    let tab = &state.tabs[&world.hidden[0]];
    let profile = &tab.profile_id;
    let marker = &tab.url;
    let next = parked(&state, tab, world.app.store.ids(), 10).unwrap();
    assert!(
        device_tabs_value(&state, profile, "desktop")
            .to_string()
            .contains(marker)
    );
    assert!(Arc::ptr_eq(&state.history, &next.history));
    assert_eq!(
        extract_values(&state, |_| None),
        extract_values(&next, |_| None)
    );
    let disk = reopened(&next);
    for s in [&next, &disk] {
        assert!(s.session_json().contains(marker));
        assert_eq!(Shelf::load(s).unwrap().entries[0].closed.tab.url, *marker);
        for payload in [
            device_tabs_value(s, profile, "desktop").to_string(),
            serde_json::to_string(&extract_values(s, |_| None)).unwrap(),
            serde_json::to_string(&*s.profiles).unwrap(),
            serde_json::to_string(&*s.settings).unwrap(),
        ] {
            assert!(!payload.contains(marker));
            assert!(!payload.contains(KEY));
        }
    }
}

#[test]
fn adjacent_tabs_keep_their_places_across_restart_in_all_parking_and_restore_orders() {
    let _scope = ControlScope::isolated();
    let world = World::new(3);
    let base = world.app.store.snapshot();
    let first = &base.tabs[&world.hidden[0]];
    let (window, profile) = (&first.window_id, &first.profile_id);
    let expected = order(&base, window, profile);
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for saving in orders {
        let mut state = (*base).clone();
        for id in saving {
            let tab = &state.tabs[&world.hidden[id]];
            state = parked(&state, tab, world.app.store.ids(), 10).unwrap();
        }
        let disk = reopened(&state);
        let entries = Shelf::load(&disk).unwrap().entries;
        for loading in orders {
            let ids = IdGen::with_launch("restarted");
            let mut result = disk.clone();
            for id in loading {
                let token = entries[id].closed.id.as_str();
                result = restored(&result, window, profile, token, &ids, 20).unwrap();
                assert!(restored(&result, window, profile, token, &ids, 21).is_none());
            }
            assert_eq!(
                order(&result, window, profile),
                expected,
                "{saving:?}, {loading:?}"
            );
            assert!(!result.persisted.extra.contains_key(KEY));
            assert_eq!(result.closed.tabs.len(), base.closed.tabs.len());
        }
    }
}

#[test]
fn private_ghost_pinned_active_and_busy_tabs_stay_off_the_shelf() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let base = world.app.store.snapshot();
    let tab = &base.tabs[&world.hidden[0]];
    let (window, profile) = (&tab.window_id, &tab.profile_id);
    let allowed = |t: &Tab| eligible(&base, window, profile, t);
    assert!(allowed(tab));
    assert!(!allowed(&base.tabs[&world.front]));
    for flag in 1u16..256 {
        let mut candidate = (**tab).clone();
        if flag & 1 != 0 {
            candidate.live.ghost_url = Some("https://secret.example/".into());
        }
        if flag & 2 != 0 {
            candidate.profile_id = ProfileId::incognito(window, profile);
        }
        if flag & 4 != 0 {
            candidate.pin = Some(TabPin::Row);
        }
        if flag & 8 != 0 {
            candidate.live.audible = true;
        }
        if flag & 16 != 0 {
            candidate.live.loading = true;
        }
        if flag & 32 != 0 {
            candidate.live.peek = true;
        }
        if flag & 64 != 0 {
            candidate.url = "https://user:pass@example.org/".into();
        }
        if flag & 128 != 0 {
            candidate.live.fullscreen = true;
        }
        assert!(!allowed(&candidate), "{flag}");
    }
    let mut changed = (**tab).clone();
    changed.page.nav_seq += 1;
    assert_ne!(key(tab), key(&changed));
    assert!(park(&world.app, window, profile, &key(&changed)).is_none());
}

#[test]
fn profile_reuse_malformed_data_and_unknown_versions_fail_closed() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let base = world.app.store.snapshot();
    let tab = &base.tabs[&world.hidden[0]];
    let ids = world.app.store.ids();
    let (window, profile) = (&tab.window_id, &tab.profile_id);
    let mut next = parked(&base, tab, ids, 5).unwrap();
    let entries = Shelf::load(&next).unwrap().entries;
    let token = entries[0].closed.id.as_str();
    let other = ProfileId::new("unrelated");
    assert!(restored(&next, window, &other, token, ids, 6).is_none());
    assert!(list(&next, window, &other, "", 0, 0).rows.is_empty());
    Arc::make_mut(Arc::make_mut(&mut next.profiles).get_mut(profile).unwrap()).created_at += 1;
    assert!(restored(&next, window, profile, token, ids, 6).is_none());
    assert!(
        !list(&next, window, profile, "", 0, 0)
            .rows
            .iter()
            .any(|r| r.detail.contains(&tab.url))
    );
    for bad in [
        serde_json::json!({"version": 2, "entries":[]}),
        serde_json::json!({"version": 1, "entries":[{}]}),
        serde_json::json!({"version": 1, "entries":vec![0; MAX_TABS + 1]}),
    ] {
        let mut corrupt = (*base).clone();
        Arc::make_mut(&mut corrupt.persisted)
            .extra
            .insert(KEY.into(), bad.clone());
        assert!(parked(&corrupt, tab, ids, 7).is_none());
        assert_eq!(corrupt.persisted.extra[KEY], bad);
    }
}

#[test]
fn restore_prefers_the_original_window_then_falls_back_to_the_callers_matching_window() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let base = world.app.store.snapshot();
    let ids = world.app.store.ids();
    let tab = &base.tabs[&world.hidden[0]];
    let (original, profile) = (&tab.window_id, &tab.profile_id);
    let parked = parked(&base, tab, ids, 10).unwrap();
    let entries = Shelf::load(&parked).unwrap().entries;
    let token = entries[0].closed.id.as_str();
    let (both, opened) = parked
        .reduce(
            Action::OpenWindow {
                kind: WindowKind::Main,
                profile: Some(profile.clone()),
                url: Some("https://second.example/".into()),
                frame: None,
            },
            12,
            ids,
        )
        .unwrap();
    let caller = opened.window.unwrap();
    let restored_to_original = restored(&both, &caller, profile, token, ids, 14).unwrap();
    assert_eq!(
        restored_to_original
            .active_tab(original.as_str())
            .unwrap()
            .url,
        tab.url
    );
    assert_eq!(
        restored_to_original
            .active_tab(caller.as_str())
            .unwrap()
            .url,
        "https://second.example/"
    );
    let (single, _) = both
        .reduce(
            Action::CloseWindow {
                window: original.clone(),
            },
            16,
            ids,
        )
        .unwrap();
    let restored_to_caller = restored(&single, &caller, profile, token, ids, 18).unwrap();
    assert_eq!(
        restored_to_caller.active_tab(caller.as_str()).unwrap().url,
        tab.url
    );
    assert_eq!(
        restored_to_caller.closed.windows.len(),
        single.closed.windows.len()
    );
}

#[test]
fn list_separates_active_and_parked_items_and_clamps_untrusted_page_numbers() {
    let _scope = ControlScope::isolated();
    let world = World::new(PAGE + 2);
    let base = world.app.store.snapshot();
    let tab = &base.tabs[&world.hidden[0]];
    let parked = parked(&base, tab, world.app.store.ids(), 10).unwrap();
    let render = |page| {
        list(
            &parked,
            &tab.window_id,
            &tab.profile_id,
            "",
            usize::MAX,
            page,
        )
    };
    let first = render(0);
    let last = render(usize::MAX);
    for (page, count) in [(first, PAGE), (last, 1)] {
        let items = page
            .rows
            .iter()
            .filter_map(|r| r.buttons.first())
            .collect::<Vec<_>>();
        assert_eq!(
            items
                .iter()
                .filter(|b| b.action.starts_with("restore:"))
                .count(),
            1
        );
        assert_eq!(
            items
                .iter()
                .filter(|b| b.action.starts_with("park:"))
                .count(),
            count
        );
        assert!(items[0].action.starts_with("restore:"));
        assert!(items[1].action.starts_with("open:"));
    }
}

#[test]
fn closing_a_selection_is_atomic_when_one_member_is_missing_repeated_or_visible() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let state = world.app.store.snapshot();
    let first = &world.hidden[0];
    let home = state
        .active_tab(state.tabs[first].window_id.as_str())
        .unwrap();
    let guard = KeptOpen::of(&state);
    assert!(guard.close_if_all_idle(&world.hidden).is_some());
    assert!(guard.close_if_all_idle(&[]).is_none());
    for invalid in [TabId::new("absent"), first.clone(), home.id.clone()] {
        assert!(guard.close_if_all_idle(&[first.clone(), invalid]).is_none());
    }
}
