use super::records::KEY;
use super::*;
use crate::control_scope::ControlScope;
use crate::tab_lifecycle::tests::World;
use yukon_state::Action;
use yukon_state::model::Orientation;
use yukon_state::persistence::session::{LoadOptions, session_from_doc};
use yukon_state::windows::WindowKind;
use yukon_sync::adapters::{settings::extract_values, tabs::device_tabs_value};

fn reopened(state: &BrowserState) -> BrowserState {
    let (data, _) = session_from_doc(
        serde_json::from_str(&state.session_json()).unwrap(),
        LoadOptions::default(),
    );
    BrowserState::from_session(data, 42)
}

fn begin(app: &AppCoordinator, window: &WindowId, scope: Option<LockScope>) -> Arc<Attempt> {
    let attempt = Attempt::new(&app.store().snapshot(), window, scope).unwrap();
    app.fieldkit.lock.lock().begin(attempt).unwrap()
}

#[test]
fn private_tab_lock_survives_restart_without_synchronizing_the_lock_or_copying_page_data() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let base = app.store().snapshot();
    let tab = &base.tabs[&world.front];
    let window = &tab.window_id;
    assert!(!app.has_private_locks());
    assert!(app.seed_private_lock(window, LockScope::Tab));
    assert!(app.has_private_locks());
    assert_eq!(app.private_lock(window), Some(LockScope::Tab));
    assert!(app.private_tab_locked(&world.front));
    assert!(!app.private_tab_locked(&world.hidden[0]));
    assert!(!app.seed_private_lock(window, LockScope::Tab));
    let state = app.store().snapshot();
    let disk = reopened(&state);
    for snapshot in [&*state, &disk] {
        assert!(AppCoordinator::private_tab_locked_in(
            snapshot,
            &world.front
        ));
        assert!(!AppCoordinator::private_workspace_locked_in(
            snapshot,
            &tab.profile_id
        ));
        assert!(!snapshot.persisted.extra[KEY].to_string().contains(&tab.url));
        assert!(
            !device_tabs_value(snapshot, &tab.profile_id, "desktop")
                .to_string()
                .contains(KEY)
        );
        assert!(
            !serde_json::to_string(&extract_values(snapshot, |_| None))
                .unwrap()
                .contains(KEY)
        );
    }
    let mut reused = disk;
    Arc::make_mut(Arc::make_mut(&mut reused.tabs).get_mut(&tab.id).unwrap()).created_at += 1;
    assert!(!AppCoordinator::private_tab_locked_in(&reused, &tab.id));
    let ticket = begin(app, window, None);
    assert!(commit(app, &ticket, true));
    app.fieldkit.lock.lock().end(&ticket);
    assert!(!app.has_private_locks());
    assert!(
        !reopened(&app.store().snapshot())
            .persisted
            .extra
            .contains_key(KEY)
    );
}

#[test]
fn workspace_covers_new_windows_and_no_active_tab_and_is_bound_to_profile_identity() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let base = app.store().snapshot();
    let tab = &base.tabs[&world.front];
    let window = &tab.window_id;
    assert!(app.seed_private_lock(window, LockScope::Workspace));
    let other = app
        .store()
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(tab.profile_id.clone()),
            frame: None,
            url: None,
        })
        .unwrap()
        .window
        .unwrap();
    for host in [window, &other] {
        assert_eq!(app.private_lock(host), Some(LockScope::Workspace));
    }
    assert!(app.private_tab_locked(&world.hidden[0]));
    let mut state = reopened(&app.store().snapshot());
    assert!(AppCoordinator::private_workspace_locked_in(
        &state,
        &tab.profile_id
    ));
    let host = Arc::make_mut(Arc::make_mut(&mut state.windows).get_mut(window).unwrap());
    host.active_tab_ids.clear();
    assert!(state.active_tab(window.as_str()).is_none());
    assert_eq!(
        Target::visible(&state, window).unwrap().scope,
        LockScope::Workspace
    );
    Arc::make_mut(
        Arc::make_mut(&mut state.profiles)
            .get_mut(&tab.profile_id)
            .unwrap(),
    )
    .created_at += 1;
    assert!(Target::visible(&state, window).is_none());
    let ticket = begin(app, &other, None);
    assert!(commit(app, &ticket, true));
    app.fieldkit.lock.lock().end(&ticket);
    assert_eq!(app.private_lock(window), None);
    assert_eq!(app.private_lock(&other), None);
}

#[test]
fn protected_views_hide_private_details_without_rewriting_tabs_or_cloning_unlocked_pages() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let base = app.store().snapshot();
    assert!(Arc::ptr_eq(&base, &protect_tab_details(base.clone())));
    let window = &base.tabs[&world.front].window_id;
    assert!(app.seed_private_lock(window, LockScope::Tab));
    let state = app.store().snapshot();
    let visible = protect_tab_details(state.clone());
    let masked = &visible.tabs[&world.front];
    assert!(masked.url.is_empty());
    assert_eq!(masked.title, t("Tab locked"));
    assert!(
        masked.custom_title.is_none() && masked.favicon.is_none() && masked.pinned_url.is_none()
    );
    assert_eq!(state.tabs[&world.front].url, base.tabs[&world.front].url);
    assert!(!state.tabs[&world.front].url.is_empty());
    assert!(Arc::ptr_eq(
        &state.tabs[&world.hidden[0]],
        &visible.tabs[&world.hidden[0]]
    ));
}

#[test]
fn background_tab_only_covers_the_window_when_visible_in_a_split() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let state = app.store().snapshot();
    let window = &state.tabs[&world.front].window_id;
    assert!(app.seed_private_lock(window, LockScope::Tab));
    let activate = || {
        app.store()
            .dispatch(Action::ActivateTab {
                tab: world.hidden[0].clone(),
            })
            .unwrap()
    };
    activate();
    assert_eq!(app.private_lock(window), None);
    assert!(app.has_private_locks());
    app.store()
        .dispatch(Action::SplitTabs {
            tabs: vec![world.front.clone(), world.hidden[0].clone()],
            orientation: Orientation::Vertical,
        })
        .unwrap();
    if app
        .store()
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        != world.hidden[0]
    {
        activate();
    }
    assert_eq!(app.private_lock(window), Some(LockScope::Tab));
    let ticket = begin(app, window, None);
    assert!(commit(app, &ticket, true));
    app.fieldkit.lock.lock().end(&ticket);
    assert!(!app.has_private_locks());
}

#[test]
fn late_or_denied_answers_cannot_unlock_a_different_tab_or_reuse_an_old_request() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let state = app.store().snapshot();
    let window = &state.tabs[&world.front].window_id;
    drop(begin(app, window, Some(LockScope::Tab)));
    let initial = begin(app, window, Some(LockScope::Tab));
    assert!(!commit(app, &initial, false));
    assert!(!app.has_private_locks());
    app.fieldkit.lock.lock().end(&initial);
    assert!(app.seed_private_lock(window, LockScope::Tab));
    let first = begin(app, window, None);
    assert!(app.fieldkit.lock.lock().begin((*first).clone()).is_none());
    assert!(!commit(app, &first, false));
    app.invalidate_private_auth();
    assert!(!commit(app, &first, true));
    app.fieldkit.lock.lock().end(&first);
    let second = begin(app, window, None);
    assert!(!commit(app, &first, true));
    app.fieldkit.lock.lock().end(&first);
    assert!(app.fieldkit.lock.lock().ready(&second));
    for id in [&world.hidden[0], &world.front] {
        app.store()
            .dispatch(Action::ActivateTab { tab: id.clone() })
            .unwrap();
    }
    assert!(!commit(app, &second, true));
    assert!(app.private_tab_locked(&world.front));
    app.fieldkit.lock.lock().end(&second);
    let third = begin(app, window, None);
    assert!(commit(app, &third, true));
    app.fieldkit.lock.lock().end(&third);
    assert!(!app.has_private_locks());
}

#[test]
fn malformed_metadata_requires_authentication_and_does_not_remove_other_session_data() {
    let _scope = ControlScope::isolated();
    let world = World::new(0);
    let app = &world.app;
    let state = app.store().snapshot();
    let window = &state.tabs[&world.front].window_id;
    app.store()
        .edit(|base| {
            let mut next = base.clone();
            Arc::make_mut(&mut next.persisted)
                .extra
                .insert(KEY.into(), serde_json::Value::Null);
            Some((next, ()))
        })
        .unwrap();
    assert!(app.has_private_locks());
    assert_eq!(app.private_lock(window), Some(LockScope::Workspace));
    let ticket = begin(app, window, None);
    assert!(!commit(app, &ticket, false));
    assert!(app.has_private_locks());
    assert!(commit(app, &ticket, true));
    app.fieldkit.lock.lock().end(&ticket);
    assert_eq!(
        app.store().snapshot().persisted.extra,
        state.persisted.extra
    );
}

#[test]
fn stale_navigation_or_owner_change_invalidates_an_in_flight_lock() {
    let _scope = ControlScope::isolated();
    let world = World::new(0);
    let app = &world.app;
    let state = app.store().snapshot();
    let tab = &state.tabs[&world.front];
    let window = &tab.window_id;
    for mode in 0..3 {
        let mut next = (*state).clone();
        let current = Arc::make_mut(Arc::make_mut(&mut next.tabs).get_mut(&tab.id).unwrap());
        match mode {
            0 => current.page.nav_seq += 1,
            1 => current.profile_generation += 1,
            _ => current.created_at += 1,
        }
        let ticket = begin(app, window, Some(LockScope::Tab));
        app.fieldkit.lock.lock().observe(&next);
        app.fieldkit.lock.lock().observe(&state);
        assert!(!commit(app, &ticket, true));
        assert!(!app.has_private_locks());
    }
}

#[test]
fn a_canceled_or_expired_response_keeps_the_cover_and_releases_the_prompt_slot() {
    let _scope = ControlScope::isolated();
    let world = World::new(0);
    let app = &world.app;
    let state = app.store().snapshot();
    let window = &state.tabs[&world.front].window_id;
    assert!(app.seed_private_lock(window, LockScope::Tab));
    for (current, seconds, granted) in [(false, 0, true), (true, 120, true), (true, 1, false)] {
        let ticket = begin(app, window, None);
        assert!(!finish(
            app,
            &ticket,
            current,
            Duration::from_secs(seconds),
            granted
        ));
        assert!(!app.fieldkit.lock.lock().ready(&ticket));
        assert_eq!(app.private_lock(window), Some(LockScope::Tab));
    }
    let ticket = begin(app, window, None);
    assert!(finish(app, &ticket, true, Duration::from_secs(119), true));
    assert_eq!(app.private_lock(window), None);
}
