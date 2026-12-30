use super::*;
use crate::icon_loader::tests::StoredIcons;
use serde_json::json;
use yukon_engine::mock::MockCall;
use yukon_state::actions::PageUpdate;
use yukon_state::{Action, NewTab};
use yukon_ui::fieldkit::{Origin, Tool};

const URL: &str = "https://shop.reset.example:8443/cart?token=secret#receipt";

#[test]
fn scope_is_a_whole_site_and_never_a_suffix_or_part_of_an_ip() {
    assert!(valid_site("shop.reset.example", "reset.example"));
    assert!(valid_site("localhost", "localhost"));
    assert!(valid_site("[::1]", "[::1]"));
    for (host, site) in [
        ("shop.reset.example", ""),
        ("shop.reset.example", "example"),
        ("notreset.example", "reset.example"),
        ("shop.reset.example", "elsewhere.example"),
        ("192.168.10.1", "10.1"),
    ] {
        assert!(!valid_site(host, site));
    }
}

#[test]
fn permits_require_an_unexpired_review_for_the_same_window_target_and_action() {
    let window = WindowId::new("one");
    let other = WindowId::new("two");
    for mask in 0..128 {
        let mut state = State::default();
        let issued = state.issue(&window, 7, "reset");
        if mask & 1 != 0 {
            state.pending.get_mut(&window).unwrap().issued -= LIFETIME;
        }
        if mask & 2 != 0 {
            state.issue(&window, 7, "reset");
        }
        if mask & 4 != 0 {
            clear(&mut state, |_| true);
        }
        if mask & 8 != 0 {
            state.take(&window, 7, &issued);
        }
        let owner = if mask & 16 != 0 { &other } else { &window };
        let stamp = if mask & 32 != 0 { 8 } else { 7 };
        let action = if mask & 64 != 0 {
            "reset:forged"
        } else {
            &issued
        };
        assert_eq!(state.take(owner, stamp, action), mask == 0, "case {mask}");
        assert!(!state.take(owner, stamp, action), "replay {mask}");
    }
}

#[test]
fn partial_or_missing_results_never_claim_success() {
    let success = t("Site data cleared.");
    for data in [
        None,
        Some(json!({"storage":true})),
        Some(json!({"storage":false,"cookies":42})),
        Some(json!({"storage":true,"cookies":false})),
    ] {
        assert_ne!(
            outcome("reset.example", false, data.as_ref()).message,
            success
        );
    }
    assert_eq!(
        outcome("reset.example", true, Some(&json!({"storage":true}))).message,
        success
    );
}

fn open(world: &StoredIcons, in_container: bool) -> Origin {
    let app = &world.app;
    let state = app.shown_state();
    let window = state.focus_order.first().unwrap().clone();
    let profile = world.profile.clone();
    let container = in_container.then(|| state.profiles[&profile].containers[1].id.clone());
    world
        .engine
        .set_service_handler("ac_registrable_domains", |_, _| {
            Ok(json!({"domains":["reset.example"]}))
        });
    let tab = app
        .dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(URL.into()),
                container,
                ..Default::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    app.reconcile();
    app.pump();
    let page = app.engine_tab(&tab).unwrap();
    world.engine.set_committed_page(page, URL).unwrap();
    world.engine.set_page(page, URL, false).unwrap();
    app.dispatch_action(Action::UpdatePage {
        tab: tab.clone(),
        update: PageUpdate {
            url: Some(URL.into()),
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    Origin {
        window,
        profile,
        tab,
    }
}

fn send(world: &StoredIcons, origin: &Origin, action: &str) -> oneshot::Receiver<Panel> {
    let app = &world.app;
    let request = Request {
        navigation: app.shown_state().tabs[&origin.tab].page.nav_seq,
        origin: origin.clone(),
        tool: Tool::Reset,
        generation: app.fieldkit.generation(),
        input: String::new(),
        action: action.to_owned(),
    };
    let reply = app.run_tool(request);
    app.pump();
    reply
}

fn wait(world: &StoredIcons, mut reply: oneshot::Receiver<Panel>) -> Panel {
    world.wait_for("site reset replies", || reply.try_recv().unwrap())
}

fn ask(world: &StoredIcons, origin: &Origin) -> (String, oneshot::Receiver<Panel>) {
    let panel = wait(world, send(world, origin, ""));
    assert_eq!(
        panel.rows[0].detail, "https://shop.reset.example:8443",
        "{panel:?}"
    );
    assert!(panel.rows[1].detail.contains("reset.example"));
    assert!(!format!("{panel:?}").contains("secret"));
    let action = panel.rows.last().unwrap().buttons[0].action.clone();
    world.app.hold_confirmations();
    let reply = send(world, origin, &action);
    assert_eq!(world.app.held_confirmations(), 1);
    (action, reply)
}

fn clears(world: &StoredIcons) -> Vec<MockCall> {
    world
        .engine
        .calls()
        .into_iter()
        .filter(|call| match call {
            MockCall::Service { name, .. } => {
                name == "ac_site_data_clear" || name == "ac_browsing_data_clear"
            }
            MockCall::ClearBrowsingData(..)
            | MockCall::ContainerClear(..)
            | MockCall::ContainerDelete(..) => true,
            _ => false,
        })
        .collect()
}

#[test]
fn an_unverified_site_or_private_origin_never_offers_a_reset() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = StoredIcons::new();
    let origin = open(&world, false);
    let mut private = origin.clone();
    private.profile = ProfileId::incognito(&origin.window, &origin.profile);
    assert!(wait(&world, send(&world, &private, "")).rows.is_empty());
    let url = "https://unverified.reset.invalid/";
    let page = world.app.engine_tab(&origin.tab).unwrap();
    world
        .engine
        .set_service_handler("ac_registrable_domains", |_, _| {
            Ok(json!({"domains":["unrelated.invalid"]}))
        });
    world.engine.set_committed_page(page, url).unwrap();
    world.engine.set_page(page, url, false).unwrap();
    world
        .app
        .dispatch_action(Action::UpdatePage {
            tab: origin.tab.clone(),
            update: PageUpdate {
                url: Some(url.into()),
                loading: Some(false),
                ..Default::default()
            },
        })
        .unwrap();
    let panel = wait(&world, send(&world, &origin, ""));
    assert_eq!(
        panel.message,
        t("Yukon couldn’t verify the site boundary. No data was cleared.")
    );
    assert!(clears(&world).is_empty());
}

#[test]
fn cancelled_dismissed_or_replaced_documents_cannot_clear_data() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = StoredIcons::new();
    let origin = open(&world, false);
    let (action, reply) = ask(&world, &origin);
    assert!(clears(&world).is_empty());
    world.app.answer_held_confirmations(false);
    assert_eq!(
        wait(&world, reply).message,
        t("Reset cancelled. No data was cleared.")
    );
    assert_eq!(
        wait(&world, send(&world, &origin, &action)).message,
        stale().message
    );
    let (_, reply) = ask(&world, &origin);
    drop(reply);
    world.app.answer_held_confirmations(true);
    world.app.poll_parked();
    assert!(
        !world
            .app
            .fieldkit
            .reset
            .lock()
            .pending
            .contains_key(&origin.window)
    );
    assert!(clears(&world).is_empty());
    let (_, reply) = ask(&world, &origin);
    let tab = world.app.engine_tab(&origin.tab).unwrap();
    world.engine.set_committed_page(tab, URL).unwrap();
    world.app.answer_held_confirmations(true);
    assert_eq!(wait(&world, reply).message, stale().message);
    let (_, reply) = ask(&world, &origin);
    world
        .engine
        .set_committed_page(tab, "https://other.example/")
        .unwrap();
    world.app.answer_held_confirmations(true);
    assert_eq!(wait(&world, reply).message, stale().message);
    assert!(clears(&world).is_empty());
}

#[test]
fn switching_away_invalidates_confirmation() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = StoredIcons::new();
    let origin = open(&world, false);
    let (_, mut reply) = ask(&world, &origin);
    let next = world
        .app
        .dispatch_action(Action::NewTab {
            window: origin.window.clone(),
            tab: NewTab::default(),
        })
        .unwrap()
        .tab
        .unwrap();
    assert_ne!(next, origin.tab);
    assert_eq!(
        world
            .app
            .shown_state()
            .active_tab(origin.window.as_str())
            .unwrap()
            .id,
        next
    );
    world.app.answer_held_confirmations(true);
    let result = world.wait_for("the stale request finishes", || {
        reply.try_recv().transpose()
    });
    assert!(result.is_err(), "{result:?}");
    assert!(clears(&world).is_empty());
}

#[test]
fn approved_reset_only_targets_the_reviewed_site_and_storage_once() {
    let _scope = crate::control_scope::ControlScope::isolated();
    for in_container in [false, true] {
        let world = StoredIcons::new();
        let origin = open(&world, in_container);
        world
            .engine
            .set_service_handler("ac_site_data_clear", |_, _| {
                Ok(json!({"domain":"reset.example","cookies":3,"storage":true}))
            });
        let (action, reply) = ask(&world, &origin);
        assert!(clears(&world).is_empty());
        world.app.answer_held_confirmations(true);
        let done = wait(&world, reply);
        assert_eq!(done.message, t("Site data cleared."), "{done:?}");
        assert_eq!(
            wait(&world, send(&world, &origin, &action)).message,
            stale().message
        );
        let expected = "https://shop.reset.example:8443";
        if in_container {
            let state = world.app.shown_state();
            let id = state.tabs[&origin.tab].container_id.as_ref().unwrap();
            assert_eq!(
                clears(&world),
                [MockCall::ContainerClear(
                    world.app.engine_profile(&origin.profile).unwrap(),
                    id.to_string(),
                    vec![
                        yukon_engine::BrowsingDataKind::SiteData,
                        yukon_engine::BrowsingDataKind::Cache
                    ],
                    Some(expected.into()),
                )]
            );
        } else {
            assert_eq!(
                clears(&world),
                [MockCall::Service {
                    name: "ac_site_data_clear".into(),
                    profile_dir: world.app.service_profile_dir(&origin.profile).unwrap(),
                    args: json!({"origin":expected}),
                }]
            );
            assert!(done.rows[0].detail.contains('3'));
        }
    }
}
