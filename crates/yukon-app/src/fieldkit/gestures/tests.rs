use super::*;
use crate::control_scope::ControlScope;
use crate::mouse_gestures::strokes::Direction::{Down, Left, Right, Up};
use yukon_engine::MockBrowserEngine;
use yukon_state::persistence::session::{LoadOptions, SessionData, session_from_doc};
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserStore, IdGen};
use yukon_ui::fieldkit::{Origin, Tool};

fn fresh() -> BrowserState {
    BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0)
}

#[test]
fn the_shape_table_covers_exactly_the_reachable_one_and_two_segment_paths() {
    let defaults = Bindings::default();
    let mut count = 0;
    for first in [Left, Right, Up, Down] {
        let single = [first];
        assert_eq!(SHAPES.iter().filter(|s| s.path == single).count(), 1);
        for second in [Left, Right, Up, Down] {
            let path = [first, second];
            assert_eq!(
                SHAPES.iter().filter(|s| s.path == path).count(),
                usize::from(first != second)
            );
            for third in [Left, Right, Up, Down] {
                assert!(defaults.action(&[first, second, third]).is_none());
            }
        }
    }
    for shape in SHAPES {
        assert_eq!(SHAPES.iter().filter(|s| s.key == shape.key).count(), 1);
        assert_eq!(
            SHAPES.iter().filter(|s| s.arrows == shape.arrows).count(),
            1
        );
        count += usize::from(defaults.action(shape.path).is_some());
    }
    assert_eq!(count, ACTIONS.len());
    for (path, action) in ACTIONS {
        assert_eq!(defaults.action(path), Some(*action));
    }
    assert!(defaults.action(&[]).is_none());
}

#[test]
fn every_assignment_round_trips_without_changing_another_gesture_or_enabling_the_switch() {
    let state = fresh();
    let profile = ProfileId::default_profile();
    let defaults = Bindings::default();
    for shape in SHAPES {
        for selected in ACTIONS
            .iter()
            .map(|(_, action)| Some(*action))
            .chain([None])
        {
            let name = selected.map_or("none", |a| a.command);
            let action = format!("set:{}:{name}", shape.key);
            let next = write(&state, &profile, &action).unwrap();
            let doc = serde_json::from_str(&next.session_json()).unwrap();
            let (session, _) = session_from_doc(doc, LoadOptions::default());
            let loaded = BrowserState::from_session(session, 100);
            let assigned = bindings(&loaded, &profile);
            assert!(!loaded.settings.mouse_gestures);
            for other in SHAPES {
                let expected = if other.key == shape.key {
                    selected
                } else {
                    defaults.action(other.path)
                };
                assert_eq!(assigned.action(other.path), expected, "{action}");
            }
            let reset = write(&loaded, &profile, "reset:confirm").unwrap();
            assert!(!reset.persisted.extra.contains_key(KEY));
        }
    }
}

#[test]
fn bad_or_foreign_mappings_never_run_a_command_or_overwrite_unrelated_data() {
    let profile = ProfileId::default_profile();
    let mut state = fresh();
    let private = ProfileId::incognito(&yukon_state::WindowId::new("private"), &profile);
    for action in [
        "set:l:quit",
        "set:r:closeAllTabs",
        "set::reload",
        "set:l:",
        "set:l:reload:ignore",
        "set:ldu:newTab",
        "set:ud:javascript:alert(1)",
        "reset",
    ] {
        assert!(write(&state, &profile, action).is_none());
    }
    for id in [&private, &ProfileId::new("deleted")] {
        assert!(write(&state, id, "set:l:forward").is_none());
    }
    state = write(&state, &profile, "set:l:forward").unwrap();
    assert_eq!(bindings(&state, &private), Bindings::default());
    let owner = key(&state, &profile).unwrap();
    let bad = serde_json::json!({"dr": "quit", "r": true, "ud": "newTab", "l": "none"});
    Arc::make_mut(&mut state.persisted)
        .extra
        .get_mut(KEY)
        .unwrap()[owner] = bad;
    let configured = bindings(&state, &profile);
    assert_eq!(configured.action(&[Down, Right]), None);
    assert_eq!(configured.action(&[Right]), None);
    assert_eq!(configured.action(&[Left]), None);
    assert_eq!(configured.action(&[Up, Down]).unwrap().command, "newTab");
    let changed = write(&state, &profile, "set:ld:forward").unwrap();
    let changed = bindings(&changed, &profile);
    assert_eq!(changed.action(&[Down, Right]), None);
    assert_eq!(changed.action(&[Right]), None);
    assert_eq!(changed.action(&[Left, Down]).unwrap().command, "forward");
}

#[test]
fn panel_edits_the_existing_switch_and_confirms_reset_without_reenabling_it() {
    let _scope = ControlScope::isolated();
    let store = Arc::new(BrowserStore::in_memory(
        fresh(),
        IdGen::with_launch("gestures"),
    ));
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: None,
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let snapshot = store.snapshot();
    let tab = snapshot.active_tab(window.as_str()).unwrap();
    let origin = Origin {
        window,
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    };
    let app = AppCoordinator::new(
        store,
        Arc::new(MockBrowserEngine::started()),
        crate::CoordinatorConfig::default(),
    );
    let request = |action: &str| Request {
        navigation: tab.page.nav_seq,
        origin: origin.clone(),
        generation: app.fieldkit.generation(),
        tool: Tool::Gestures,
        action: action.to_owned(),
        input: String::new(),
    };
    let show = |action: &str| run(&app, &request(action));
    let current = || bindings(&app.store().snapshot(), &origin.profile);
    assert_eq!(show("").rows[0].buttons[0].action, "on");
    assert_eq!(show("on").rows[0].buttons[0].action, "off");
    assert!(app.store().snapshot().settings.mouse_gestures);
    let picker = show("edit:u");
    assert!(
        picker
            .rows
            .iter()
            .flat_map(|row| &row.buttons)
            .any(|button| button.action == "set:u:newTab")
    );
    show("set:u:newTab");
    assert_eq!(current().action(&[Up]).unwrap().command, "newTab");
    show("off");
    assert!(!app.store().snapshot().settings.mouse_gestures);
    assert_eq!(show("reset").rows[0].buttons[0].action, "reset:confirm");
    assert_ne!(current(), Bindings::default());
    for action in ["on", "set:u:none", "reset:confirm"] {
        let mut stale = request(action);
        stale.navigation = stale.navigation.wrapping_add(1);
        assert!(run(&app, &stale).rows.is_empty());
        assert!(!app.store().snapshot().settings.mouse_gestures);
        assert_ne!(current(), Bindings::default());
    }
    show("reset:confirm");
    assert_eq!(current(), Bindings::default());
    assert!(!app.store().snapshot().settings.mouse_gestures);
}

#[test]
fn the_tracker_previews_and_dispatches_the_exact_selected_action_or_nothing() {
    use crate::mouse_gestures::{Point, Release, Site, Tracker, Verdict};
    use yukon_state::{TabId, WindowId};

    let profile = ProfileId::default_profile();
    let state = write(&fresh(), &profile, "set:u:newTab").unwrap();
    let state = write(&state, &profile, "set:l:none").unwrap();
    let configuration = bindings(&state, &profile);
    let mut tracker = Tracker::default();
    let site = Site {
        window: WindowId::new("gestures"),
        tab: TabId::new("test"),
        page: 1,
    };
    let start = Point::new(200., 200.);
    for (end, expected) in [
        (Point::new(200., 300.), Some("newTab")),
        (Point::new(100., 200.), None),
    ] {
        assert_eq!(
            tracker.press(1., Some(site.clone()), start, start, false),
            Verdict::Swallow
        );
        tracker.bind(configuration.clone());
        let Verdict::Draw { title, .. } = tracker.drag(end) else {
            panic!("expected the native trail");
        };
        let action = expected.and_then(allowed);
        assert_eq!(title, action.map(|a| a.title));
        let result = tracker.release(2., end, true, |_, _| true);
        let release = match action {
            Some(action) => Release::Run {
                site: site.clone(),
                action: *action,
            },
            None => Release::Unrecognized,
        };
        assert_eq!(result, release);
    }
}

#[test]
fn two_profiles_keep_distinct_bindings_and_reusing_an_id_does_not_restore_them() {
    let mut state = fresh();
    let first = ProfileId::default_profile();
    let second = ProfileId::new("work");
    let mut other = state.profiles[&first].as_ref().clone();
    other.id = second.clone();
    other.created_at = 55;
    Arc::make_mut(&mut state.profiles).insert(second.clone(), Arc::new(other));
    let state = write(&state, &first, "set:l:forward").unwrap();
    let mut state = write(&state, &second, "set:l:reload").unwrap();
    assert_eq!(
        bindings(&state, &first).action(&[Left]).unwrap().command,
        "forward"
    );
    assert_eq!(
        bindings(&state, &second).action(&[Left]).unwrap().command,
        "reload"
    );
    Arc::make_mut(Arc::make_mut(&mut state.profiles).get_mut(&second).unwrap()).created_at = 56;
    assert_eq!(bindings(&state, &second), Bindings::default());
    let state = write(&state, &first, "reset:confirm").unwrap();
    assert!(!state.persisted.extra.contains_key(KEY));
}
