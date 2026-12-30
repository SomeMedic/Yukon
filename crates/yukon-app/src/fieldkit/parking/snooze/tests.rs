use super::*;
use crate::control_scope::ControlScope;
use crate::tab_lifecycle::tests::World;
use yukon_state::persistence::session::{LoadOptions, session_from_doc};
use yukon_ui::fieldkit::LockScope;

pub(super) fn restart(state: &BrowserState) -> BrowserState {
    let (data, _) = session_from_doc(
        serde_json::from_str(&state.session_json()).unwrap(),
        LoadOptions::default(),
    );
    BrowserState::from_session(data, 42)
}

fn origin(world: &World) -> Origin {
    let state = world.app.store.snapshot();
    let tab = &state.tabs[&world.front];
    Origin {
        tab: tab.id.clone(),
        window: tab.window_id.clone(),
        profile: tab.profile_id.clone(),
    }
}

fn keys(world: &World) -> String {
    let state = world.app.store.snapshot();
    world
        .hidden
        .iter()
        .map(|id| key(&state.tabs[id]))
        .collect::<Vec<_>>()
        .join(",")
}

fn at(s: &str) -> i64 {
    s.parse::<Timestamp>().unwrap().as_millisecond()
}

#[test]
fn the_selected_instant_does_not_move_with_a_change_of_time_zone() {
    let east = TimeZone::fixed(jiff::tz::Offset::from_hours(3).unwrap());
    let west = TimeZone::fixed(jiff::tz::Offset::from_hours(-5).unwrap());
    let now = at("2026-12-31T14:00:00Z");
    let tonight = deadline("evening", "", now, &east).unwrap();
    assert_eq!(tonight, at("2026-12-31T15:00:00Z"));
    assert_eq!(deadline("evening", "", tonight, &east), None);
    let morning = deadline("tomorrow", "", now, &east).unwrap();
    assert_eq!(morning, at("2027-01-01T06:00:00Z"));
    assert_eq!(deadline("custom", "09:00", now, &east), Some(morning));
    assert_eq!(
        deadline("custom", "2027-01-01 09:00", now, &east),
        Some(morning)
    );
    assert_eq!(local_time(morning, &west).unwrap(), "2027-01-01 01:00");
}

#[test]
fn daylight_saving_skips_and_repeats_are_not_silently_shifted() {
    let east = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let now = at("2026-03-07T17:00:00Z");
    assert_eq!(
        deadline("tomorrow", "", now, &east),
        Some(at("2026-03-08T13:00:00Z"))
    );
    for input in [
        "2026-03-08 02:30",
        "2026-11-01 01:30",
        "2026-02-31 10:00",
        "2026-03-01 10:00",
        "25:00",
        "11:0",
        "",
        "15:00 UTC",
    ] {
        assert_eq!(deadline("custom", input, now, &east), None, "{input}");
    }
}

#[test]
fn group_confirmation_and_undo_preserve_the_shelf_and_do_not_switch_focus() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let app = &world.app;
    let origin = origin(&world);
    let selection = keys(&world);
    let order = |state: &BrowserState| {
        state
            .view_tabs(origin.window.as_str(), Some(&origin.profile))
            .iter()
            .map(|tab| tab.url.clone())
            .collect::<Vec<_>>()
    };
    let before = order(&app.store.snapshot());
    let request = |action: String| Request {
        generation: 0,
        navigation: 0,
        origin: origin.clone(),
        tool: Tool::Snooze,
        action,
        input: "2027-01-01 10:30".into(),
    };
    let review = view::handle(
        app,
        &request(format!("custom:{selection}")),
        10,
        &TimeZone::UTC,
    )
    .unwrap();
    assert_eq!(review.rows.len(), 3);
    assert!(!app.store.snapshot().persisted.extra.contains_key(KEY));
    let command = review.rows[0].buttons[0].action.clone();
    assert!(command.starts_with("confirm:"));
    let result = view::handle(app, &request(command), 11, &TimeZone::UTC).unwrap();
    let undo = result.rows[0].buttons[0].action.clone();
    assert!(undo.starts_with("undo:"));
    let state = app.store.snapshot();
    assert_eq!(Shelf::load(&state).unwrap().entries.len(), 2);
    let parking = super::super::list(&state, &origin.window, &origin.profile, "", 0, 0);
    assert!(
        !parking
            .rows
            .iter()
            .flat_map(|row| row.buttons.iter())
            .any(|b| b.action.starts_with("restore:"))
    );
    view::handle(app, &request(undo), 12, &TimeZone::UTC).unwrap();
    let state = app.store.snapshot();
    assert_eq!(order(&state), before);
    assert_eq!(
        state.active_tab(origin.window.as_str()).unwrap().id,
        world.front
    );
    assert!(!state.persisted.extra.contains_key(KEY));
}

#[test]
fn form_or_stale_tab_in_a_selection_keeps_every_tab_open() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let app = &world.app;
    let origin = origin(&world);
    let selection = keys(&world);
    let first = selection.split(',').next().unwrap();
    for invalid in [
        format!("{first},{first}"),
        format!("{first},unknown"),
        String::new(),
    ] {
        assert!(schedule(app, &origin, &invalid, 200, 1).is_none());
    }
    let busy = world.engine_tab(&world.hidden[1]);
    for reason in [26, 27, 100, 101, 102, 104] {
        world.engine.set_soft_keeps(busy, vec![reason]);
        assert!(schedule(app, &origin, &selection, 200, 1).is_none());
        assert!(!app.store.snapshot().persisted.extra.contains_key(KEY));
        assert!(
            world
                .hidden
                .iter()
                .all(|id| app.store.snapshot().tabs.contains_key(id))
        );
    }
    world.engine.set_soft_keeps(busy, vec![]);
    app.webkit_typed_in(&world.hidden[0]);
    assert!(schedule(app, &origin, &selection, 200, 1).is_none());
    assert!(app.seed_private_lock(&origin.window, LockScope::Workspace));
    assert!(!available(
        &app.store.snapshot(),
        &origin.window,
        &origin.profile
    ));
}

#[test]
fn early_return_and_cancel_have_distinct_results_across_restart() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let origin = origin(&world);
    let app = &world.app;
    let ids = app.store.ids();
    schedule(app, &origin, &keys(&world), 100, 1).unwrap();
    let disk = restart(&app.store.snapshot());
    let shelf = Shelf::load(&disk).unwrap();
    let first = shelf.entries[0].closed.id.as_str();
    let second = shelf.entries[1].closed.id.as_str();
    let cancelled = change(&disk, &origin, "keep", first, ids, 4).unwrap();
    let returned = change(&cancelled, &origin, "early", second, ids, 5).unwrap();
    let parked = Shelf::load(&returned).unwrap();
    assert_eq!(parked.entries.len(), 1);
    assert!(parked.entries[0].wake.is_none());
    assert_eq!(parked.entries[0].closed.id.as_str(), first);
    assert_eq!(
        returned.active_tab(origin.window.as_str()).unwrap().url,
        shelf.entries[1].closed.tab.url
    );
    assert!(change(&returned, &origin, "early", second, ids, 6).is_none());
}

#[test]
fn sensitive_addresses_locked_tabs_and_broken_input_do_not_enter_the_schedule() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let origin = origin(&world);
    let state = app.store.snapshot();
    let tab = &state.tabs[&world.hidden[0]];
    for raw in [
        "https://example.test/authorize?access_token=secret",
        "https://example.test/#secret",
        "https://user:pass@example.test/",
        "https://example.test/callback?code=secret",
    ] {
        let mut candidate = (**tab).clone();
        candidate.url = raw.to_owned();
        assert!(!can_snooze(&state, &origin, &candidate));
    }
    let item = parked_until(
        &state,
        tab,
        app.store.ids(),
        1,
        Some(Wake {
            at: 10,
            batch: "locked".into(),
        }),
    )
    .unwrap();
    let entries = Shelf::load(&item).unwrap().entries;
    assert!(app.seed_private_lock(&origin.window, LockScope::Workspace));
    let locked = app.store.snapshot();
    assert!(destination(&locked, &entries[0], None).is_none());
    assert!(!can_snooze(&locked, &origin, tab));
}
