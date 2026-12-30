use super::*;
use crate::tab_lifecycle::tests::World;
use futures::executor::block_on;
use yukon_engine::BrowserEngine;
use yukon_state::Action;
use yukon_ui::media::session::NowPlaying;

fn invoke(world: &World, action: &str) -> Panel {
    let state = world.app.shown_state();
    let front = state.tab(world.front.as_str()).unwrap();
    block_on(run(
        &world.app,
        &front.window_id,
        &front.profile_id,
        Tool::Mixer,
        action,
        "",
    ))
}

fn report(world: &World, id: &TabId, title: &str, volume: f64) {
    let state = world.app.shown_state();
    let current = NowPlaying {
        title: title.into(),
        playback: Playback::Playing,
        controllable: true,
        volume: Some(volume),
        ..Default::default()
    };
    world
        .app
        .bridge
        .lock()
        .media
        .book
        .apply(&state, id, Some(current), 1.);
    world.app.mixer_now_playing(&state, id);
}

fn muted(world: &World, id: &TabId) -> bool {
    world
        .engine
        .tab_info(world.app.engine_tab(id).unwrap())
        .unwrap()
        .muted
}

fn calls(world: &World, id: &TabId) -> Vec<f64> {
    world
        .engine
        .page_calls(world.app.engine_tab(id).unwrap())
        .into_iter()
        .filter_map(|(kind, _, json)| {
            let payload: serde_json::Value = serde_json::from_str(&json).ok()?;
            (kind == "media" && payload["action"] == "volume")
                .then(|| payload["seconds"].as_f64())?
        })
        .collect()
}

#[test]
fn the_slider_sends_whole_percentages_to_the_right_page_and_reapplies_once_per_track() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let id = &world.hidden[0];
    report(&world, id, "First song", 0.62);
    let first = invoke(&world, "");
    let row = first.rows.iter().find(|r| r.volume == Some(62)).unwrap();
    let prefix = &row.level_action;
    for invalid in ["101", "-1", "25.5", "0:0", "", "256"] {
        invoke(&world, &format!("{prefix}{invalid}"));
    }
    assert!(calls(&world, id).is_empty());
    invoke(&world, &format!("{prefix}37"));
    report(&world, id, "First song", 0.37);
    report(&world, id, "Second song", 0.);
    report(&world, id, "Second song", 0.98);
    report(&world, id, "Second song", 0.97);
    assert_eq!(calls(&world, id), vec![0.37, 0.37]);
    assert!(calls(&world, &world.front).is_empty());
    invoke(&world, &format!("{prefix}0"));
    world.pump();
    assert!(muted(&world, id));
    invoke(&world, &format!("{prefix}100"));
    world.pump();
    assert!(!muted(&world, id));
    assert_eq!(calls(&world, id).last(), Some(&1.));
}

#[test]
fn solo_switch_and_restore_leave_saved_mutes_and_page_levels_alone() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(2);
    let (a, b, quiet) = (&world.front, &world.hidden[0], &world.hidden[1]);
    report(&world, a, "One", 0.44);
    report(&world, b, "Two", 0.82);
    world.app.dispatch_quietly(Action::SetMuted {
        tab: quiet.clone(),
        muted: true,
    });
    let rows = invoke(&world, "").rows;
    let button = |rows: &[Row], value| {
        rows.iter()
            .find(|r| r.volume == Some(value))
            .unwrap()
            .buttons[0]
            .action
            .clone()
    };
    let first = invoke(&world, &button(&rows, 44));
    world.pump();
    assert!(!muted(&world, a) && muted(&world, b) && muted(&world, quiet));
    let second = invoke(&world, &button(&first.rows, 82));
    world.pump();
    assert!(muted(&world, a) && !muted(&world, b) && muted(&world, quiet));
    invoke(&world, &button(&first.rows, 44));
    world.pump();
    assert!(muted(&world, a));
    invoke(&world, &button(&second.rows, 82));
    world.pump();
    assert!(!muted(&world, a) && !muted(&world, b) && muted(&world, quiet));
    assert!(calls(&world, a).is_empty() && calls(&world, b).is_empty());
    assert_eq!(
        world.app.media_session_of(a).unwrap().now.volume,
        Some(0.44)
    );
    assert_eq!(
        world.app.media_session_of(b).unwrap().now.volume,
        Some(0.82)
    );
}

#[test]
fn navigation_releases_solo_and_stale_controls_cannot_touch_a_new_document() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let id = &world.hidden[0];
    report(&world, id, "Before", 0.42);
    let first = invoke(&world, "");
    let row = first.rows.iter().find(|r| r.volume == Some(42)).unwrap();
    invoke(&world, &row.buttons[0].action);
    world.pump();
    assert!(muted(&world, &world.front));
    world.app.dispatch_quietly(Action::Navigate {
        tab: id.clone(),
        input: "https://next.example/".into(),
    });
    world.pump();
    assert!(!muted(&world, &world.front));
    invoke(&world, &format!("{}0", row.level_action));
    invoke(&world, &row.buttons[0].action);
    world.pump();
    assert!(!muted(&world, id) && !muted(&world, &world.front));
}

#[test]
fn every_scope_transition_forgets_only_its_own_channels_and_unlocks_solo() {
    use std::sync::Arc;
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let initial = world.app.shown_state();
    let tab = initial.tab(world.front.as_str()).unwrap();
    for mask in 0..512 {
        let mut scoped = (*initial).clone();
        let mut mixer = State::default();
        let key = document(&mixer.tokens, tab);
        let channels = [Channel {
            key,
            tab,
            media: Media::default(),
        }];
        assert!(adjust(&mut mixer, &channels, &format!("level:{key}:26")).is_some());
        assert!(adjust(&mut mixer, &channels, &format!("solo:{key}")).is_some());
        let target = Arc::make_mut(Arc::make_mut(&mut scoped.tabs).get_mut(&tab.id).unwrap());
        if mask & 1 != 0 {
            target.url.push_str("#moved");
        }
        if mask & 2 != 0 {
            target.page.renew();
        }
        if mask & 4 != 0 {
            target.profile_generation += 1;
        }
        if mask & 8 != 0 {
            target.live.window_generation += 1;
        }
        if mask & 16 != 0 {
            target.live.ghost_url = Some(target.url.clone());
        }
        if mask & 32 != 0 {
            target.profile_id = ProfileId::incognito(&target.window_id, &tab.profile_id);
        }
        if mask & 64 != 0 {
            target.live.peek = true;
        }
        if mask & 128 != 0 {
            let host = Arc::make_mut(
                Arc::make_mut(&mut scoped.windows)
                    .get_mut(&tab.window_id)
                    .unwrap(),
            );
            host.profile_id = ProfileId::new("other");
        }
        if mask & 256 != 0 {
            Arc::make_mut(&mut scoped.tabs).shift_remove(&tab.id);
        }
        assert_eq!(observe(&mut mixer, &scoped), mask != 0, "change {mask}");
        assert_eq!(mixer.solo.is_empty(), mask != 0, "change {mask}");
        assert_eq!(mixer.levels.is_empty(), mask >= 4, "change {mask}");
        clear(&mut mixer, |profile| profile != &tab.profile_id);
        assert_eq!(mixer.levels.is_empty(), mask >= 4, "change {mask}");
        clear(&mut mixer, |profile| profile == &tab.profile_id);
        assert!(mixer.levels.is_empty() && mixer.solo.is_empty());
    }
}

#[test]
fn solo_never_reaches_private_tabs_or_a_different_profile() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    report(&world, &world.front, "Music", 0.41);
    let row = invoke(&world, "")
        .rows
        .into_iter()
        .find(|r| r.volume == Some(41))
        .unwrap();
    invoke(&world, &row.buttons[0].action);
    let state = world.app.shown_state();
    let normal = state.tab(world.hidden[0].as_str()).unwrap();
    assert!(world.app.mixer_silenced(&state, normal));
    for mask in 1..16 {
        let mut peer = normal.as_ref().clone();
        if mask & 1 != 0 {
            peer.live.ghost_url = Some(peer.url.clone());
        }
        if mask & 2 != 0 {
            peer.profile_id = ProfileId::incognito(&peer.window_id, &normal.profile_id);
        }
        if mask & 4 != 0 {
            peer.profile_id = ProfileId::new("work");
        }
        if mask & 8 != 0 {
            peer.window_id = WindowId::new("another");
        }
        assert!(!world.app.mixer_silenced(&state, &peer), "case {mask}");
    }
}

#[test]
fn a_new_player_gets_its_preset_and_the_sidebar_can_raise_it_from_zero() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let snapshot = world.app.shown_state();
    let tab = snapshot.tab(world.front.as_str()).unwrap();
    let key = document(&world.app.fieldkit.mixer.lock().tokens, tab);
    invoke(&world, &format!("level:{key}:64"));
    assert!(calls(&world, &tab.id).is_empty());
    report(&world, &tab.id, "Audio", 0.31);
    assert_eq!(calls(&world, &tab.id), vec![0.64]);
    invoke(&world, &format!("level:{key}:0"));
    assert!(world.app.mixer_silenced(&snapshot, tab));
    world
        .app
        .run_media_action(tab.id.clone(), MediaAction::SetVolume(0.13));
    assert!(!world.app.mixer_silenced(&snapshot, tab));
    report(&world, &tab.id, "New audio", 0.89);
    assert_eq!(calls(&world, &tab.id), vec![0.64, 0.13, 0.13]);
}

#[test]
fn audible_sources_without_a_media_element_only_offer_real_controls() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    world.app.dispatch_quietly(Action::UpdatePage {
        tab: world.front.clone(),
        update: yukon_state::actions::PageUpdate {
            audible: Some(true),
            ..Default::default()
        },
    });
    let row = invoke(&world, "")
        .rows
        .into_iter()
        .find(|r| r.volume.is_none())
        .unwrap();
    let mute = &row.buttons[1].action;
    let prefix = mute.strip_suffix('0').unwrap();
    invoke(&world, &format!("{prefix}28"));
    assert!(world.app.fieldkit.mixer.lock().levels.is_empty());
    invoke(&world, mute);
    world.pump();
    assert!(muted(&world, &world.front));
    let quiet = invoke(&world, "")
        .rows
        .into_iter()
        .find(|r| r.volume.is_none())
        .unwrap();
    invoke(&world, &quiet.buttons[1].action);
    world.pump();
    assert!(!muted(&world, &world.front));
    assert!(world.app.fieldkit.mixer.lock().levels.is_empty());
    assert!(calls(&world, &world.front).is_empty());
}

#[test]
fn tabs_opened_during_solo_stay_quiet_until_the_solo_tab_closes() {
    use yukon_state::NewTab;
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let id = &world.hidden[0];
    report(&world, id, "Solo", 0.57);
    let panel = invoke(&world, "");
    let row = panel.rows.iter().find(|r| r.volume == Some(57)).unwrap();
    invoke(&world, &row.buttons[0].action);
    let state = world.app.shown_state();
    let window = state.tab(id.as_str()).unwrap().window_id.clone();
    let newcomer = world
        .app
        .dispatch_action(Action::NewTab {
            window,
            tab: NewTab {
                url: Some("https://new.example/".into()),
                background: true,
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    world.pump();
    assert!(muted(&world, &newcomer) && muted(&world, &world.front));
    assert!(
        !world
            .app
            .shown_state()
            .tab(newcomer.as_str())
            .unwrap()
            .muted
    );
    world
        .app
        .dispatch_action(Action::CloseTabs {
            tabs: vec![id.clone()],
            last_closes_window: false,
        })
        .unwrap();
    world.pump();
    assert!(!muted(&world, &newcomer) && !muted(&world, &world.front));
}
