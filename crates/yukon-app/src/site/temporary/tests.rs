use super::*;
use crate::tab_lifecycle::tests::World;
use futures::executor::block_on;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use yukon_state::Action;

const ORIGIN: &str = "https://front.example";

fn ask(world: &World, origin: &str, kinds: &[&str]) {
    assert!(world.app.bridge.lock().prompts.permission(
        &world.front,
        &PermissionRequest {
            id: "request".into(),
            origin: origin.into(),
            permissions: kinds.iter().map(|name| (*name).to_owned()).collect(),
            extra: Default::default(),
        }
    ));
}

fn front_choice(world: &World, kinds: &[&str]) -> Choice {
    ask(world, ORIGIN, kinds);
    world
        .app
        .temporary_choice("request", PermissionResult::Accept, false)
        .ok()
        .flatten()
        .expect("current tab request")
}

fn grants(world: &World) -> Vec<Grant> {
    let state = world.app.shown_state();
    let tab = state.tab(world.front.as_str()).unwrap();
    world.app.tab_permissions(&tab.window_id, &tab.profile_id)
}

fn settings(world: &World, grant: &Grant, before: Value, after: Value) -> Arc<AtomicUsize> {
    let writes = Arc::new(AtomicUsize::new(0));
    let calls = writes.clone();
    world
        .engine
        .set_service_handler("ac_site_settings_get", move |_, args| {
            if args["origin"] != ORIGIN {
                return Ok(json!({}));
            }
            Ok(if calls.load(Ordering::SeqCst) == 0 {
                before.clone()
            } else {
                after.clone()
            })
        });
    let calls = writes.clone();
    let dir = world
        .app
        .service_profile_dir(&grant.owner.profile)
        .expect("profile directory");
    let kind = grant.kind;
    world
        .engine
        .set_service_handler("ac_site_settings_set", move |profile, args| {
            assert_eq!(profile, dir);
            assert_eq!(
                args,
                &json!({"origin": ORIGIN, "type": kind, "value": "default"})
            );
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(json!({}))
        });
    writes
}

#[test]
fn only_a_current_explicit_temporary_acceptance_can_create_a_grant() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let choice = front_choice(&world, &["camera", "microphone"]);
    for (answer, remember) in [
        (PermissionResult::Deny, false),
        (PermissionResult::Dismiss, false),
        (PermissionResult::Accept, true),
    ] {
        assert!(matches!(
            world.app.temporary_choice("request", answer, remember),
            Ok(None)
        ));
    }
    assert!(grants(&world).is_empty());
    world.app.record_tab_permission(choice);
    let first = grants(&world);
    assert_eq!(first.len(), 2);
    assert_ne!(first[0].id, first[1].id);
    assert!(
        world
            .app
            .tab_permissions(&WindowId::new("other"), &first[0].owner.profile)
            .is_empty()
    );
    assert!(
        world
            .app
            .tab_permissions(
                &world.app.shown_state().window_order[0],
                &ProfileId::new("other")
            )
            .is_empty()
    );
    for stale in [
        "http://front.example",
        "https://front.example:8443",
        "https://other.example",
        "data:text/html,hi",
    ] {
        ask(&world, stale, &["camera"]);
        assert!(
            world
                .app
                .temporary_choice("request", PermissionResult::Accept, false)
                .is_err()
        );
    }
    assert!(kinds(&[]).is_none());
    assert!(kinds(&["camera".into(), "notifications".into()]).is_none());
    assert_eq!(kinds(&["geolocation".into()]), Some(vec!["location"]));
}

#[test]
fn tab_grants_cannot_be_replayed_in_other_tabs_profiles_or_origins() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let mut choice = front_choice(&world, &["camera"]);
    choice.owner.recipient = Recipient::Webkit("first".into());
    let owner = choice.owner.clone();
    let mut grants = Grants::default();
    grants.record(choice);
    assert!(grants.covers(&owner, &["camera"]));
    assert!(!grants.covers(&owner, &["camera", "microphone"]));
    assert!(!grants.covers(&owner, &[]));
    for other in [
        Owner {
            tab: world.hidden[0].clone(),
            ..owner.clone()
        },
        Owner {
            profile: ProfileId::new("other"),
            ..owner.clone()
        },
        Owner {
            origin: "https://front.example:8443".into(),
            ..owner.clone()
        },
        Owner {
            generation: owner.generation + 1,
            ..owner.clone()
        },
        Owner {
            recipient: Recipient::Webkit("second".into()),
            ..owner
        },
    ] {
        assert!(!grants.covers(&other, &["camera"]));
    }
}

#[test]
fn removing_one_of_two_consents_waits_for_the_final_tab_before_resetting_the_site() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    let first = front_choice(&world, &["camera"]);
    let mut second = first.owner.clone();
    second.tab = world.hidden[0].clone();
    world.app.record_tab_permission(first);
    let grant = grants(&world).pop().unwrap();
    world.app.record_tab_permission(Choice {
        owner: second,
        kinds: vec!["camera"],
    });
    let writes = settings(
        &world,
        &grant,
        json!({"camera":{"value":"allow","isDefault":true}}),
        json!({}),
    );
    assert!(matches!(
        block_on(world.app.end_permission(&grant)),
        Revocation::Shared
    ));
    assert_eq!(writes.load(Ordering::SeqCst), 0);
    assert!(matches!(
        block_on(world.app.end_permission(&grant)),
        Revocation::Unchanged
    ));
}

#[test]
fn manual_revocation_rechecks_the_effective_rule_and_refuses_to_change_saved_choices() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    for (value, default) in [
        ("allow", false),
        ("block", false),
        ("block", true),
        ("ask", true),
    ] {
        world
            .app
            .record_tab_permission(front_choice(&world, &["camera"]));
        let grant = grants(&world).pop().unwrap();
        let writes = settings(
            &world,
            &grant,
            json!({"settings":{"camera":{"value":value,"isDefault":default}}}),
            json!({}),
        );
        assert!(matches!(
            block_on(world.app.end_permission(&grant)),
            Revocation::Unchanged
        ));
        assert_eq!(writes.load(Ordering::SeqCst), 0);
    }
    world
        .app
        .record_tab_permission(front_choice(&world, &["camera"]));
    let grant = grants(&world).pop().unwrap();
    for malformed in [
        json!({}),
        json!({"camera":{"value":"allow"}}),
        json!({"camera":{"value":"unknown","isDefault":true}}),
    ] {
        let writes = settings(&world, &grant, malformed, json!({}));
        assert!(matches!(
            block_on(world.app.end_permission(&grant)),
            Revocation::Unconfirmed
        ));
        assert_eq!(writes.load(Ordering::SeqCst), 0);
    }
    let before = json!({"settings":{"camera":{"value":"allow","isDefault":true}}});
    let writes = settings(&world, &grant, before.clone(), before.clone());
    assert!(matches!(
        block_on(world.app.end_permission(&grant)),
        Revocation::Unconfirmed
    ));
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert_eq!(grants(&world).len(), 1);
    let writes = settings(
        &world,
        &grant,
        before,
        json!({"settings":{"camera":{"value":"ask","isDefault":true}}}),
    );
    assert!(matches!(
        block_on(world.app.end_permission(&grant)),
        Revocation::Changed
    ));
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert!(grants(&world).is_empty());
}

#[test]
fn leaving_the_origin_revokes_the_one_time_grant_for_that_profile_and_kind() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    world
        .app
        .record_tab_permission(front_choice(&world, &["geolocation"]));
    let grant = grants(&world).pop().unwrap();
    let writes = settings(
        &world,
        &grant,
        json!({"location":{"value":"allow","isDefault":true}}),
        json!({"location":{"value":"ask","isDefault":true}}),
    );
    for (input, expected) in [
        ("https://front.example/news", 0),
        ("https://other.example/", 1),
    ] {
        world.app.dispatch_quietly(Action::Navigate {
            tab: world.front.clone(),
            input: input.into(),
        });
        world.pump();
        assert_eq!(writes.load(Ordering::SeqCst), expected);
    }
    assert!(grants(&world).is_empty());
}

#[test]
fn a_redirect_to_another_port_retires_the_consent_even_without_a_typed_navigation() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    world
        .app
        .record_tab_permission(front_choice(&world, &["camera"]));
    let grant = grants(&world).pop().unwrap();
    let writes = settings(
        &world,
        &grant,
        json!({"camera":{"value":"allow","isDefault":true}}),
        json!({"camera":{"value":"ask","isDefault":true}}),
    );
    world.app.dispatch_quietly(Action::UpdatePage {
        tab: world.front.clone(),
        update: yukon_state::PageUpdate {
            url: Some("https://front.example:8443/path".into()),
            loading: Some(false),
            ..Default::default()
        },
    });
    world.pump();
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert!(!world.app.bridge.lock().site.temporary.contains(&grant));
}

#[test]
fn closing_the_originating_tab_retires_access_even_if_a_second_tab_remains_open() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    world
        .app
        .record_tab_permission(front_choice(&world, &["microphone"]));
    let grant = grants(&world).pop().unwrap();
    let writes = settings(
        &world,
        &grant,
        json!({"microphone":{"value":"allow","isDefault":true}}),
        json!({"microphone":{"value":"ask","isDefault":true}}),
    );
    world.app.dispatch_quietly(Action::CloseTabs {
        tabs: vec![world.front.clone()],
        last_closes_window: false,
    });
    world.pump();
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert!(!world.app.bridge.lock().site.temporary.contains(&grant));
}

#[test]
fn changing_preferences_or_recreating_the_profile_invalidates_old_revoke_buttons() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = World::new(1);
    world
        .app
        .record_tab_permission(front_choice(&world, &["camera", "microphone"]));
    let old = grants(&world);
    let writes = settings(
        &world,
        &old[0],
        json!({"camera":{"value":"allow","isDefault":true}}),
        json!({}),
    );
    let dir = world
        .app
        .service_profile_dir(&old[0].owner.profile)
        .unwrap();
    world.app.forget_site_permission("another", ORIGIN, None);
    world
        .app
        .forget_site_permission(&dir, "https://different.example", None);
    assert_eq!(grants(&world).len(), 2);
    world
        .app
        .forget_site_permission(&dir, ORIGIN, Some("camera"));
    assert_eq!(grants(&world).len(), 1);
    assert!(matches!(
        block_on(world.app.end_permission(&old[0])),
        Revocation::Unchanged
    ));
    world
        .app
        .bridge
        .lock()
        .bump_profile_generation(&old[1].owner.profile);
    assert!(matches!(
        block_on(world.app.end_permission(&old[1])),
        Revocation::Unchanged
    ));
    assert!(grants(&world).is_empty());
    assert_eq!(writes.load(Ordering::SeqCst), 0);
}
