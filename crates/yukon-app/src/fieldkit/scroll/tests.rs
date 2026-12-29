use super::*;
use futures::executor::block_on;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use yukon_engine::{EngineTabId, MockBrowserEngine};
use yukon_state::NewTab;
use yukon_state::actions::PageUpdate;

fn fixture() -> (Arc<AppCoordinator>, Arc<MockBrowserEngine>, Origin) {
    let (app, mock) = crate::coordinator::tests::plain_app();
    let state = app.shown_state();
    let window = state.focus_order[0].clone();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
    let mut ids = Vec::new();
    for url in [Some("https://one.test/"), Some("https://two.test/"), None] {
        let id = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: url.map(str::to_owned),
                    ..NewTab::default()
                },
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        ids.push(id);
    }
    let tab = ids.pop().unwrap();
    for tab in ids {
        app.dispatch_action(Action::UpdatePage {
            tab,
            update: PageUpdate {
                loading: Some(false),
                ..PageUpdate::default()
            },
        })
        .unwrap();
    }
    (
        app,
        mock,
        Origin {
            window,
            profile,
            tab,
        },
    )
}

fn action(app: &AppCoordinator, origin: &Origin, command: &str) -> Panel {
    block_on(run(
        app,
        &origin.window,
        &origin.profile,
        Tool::Scroll,
        command,
        "",
    ))
}

fn pair_button(app: &AppCoordinator, origin: &Origin) -> String {
    let first = action(app, origin, "");
    assert_eq!(first.rows.len(), 2, "{}", first.message);
    let second = action(app, origin, &first.rows[0].buttons[0].action);
    assert_eq!(second.rows.len(), 2, "{}", second.message);
    second.rows[1].buttons[0].action.clone()
}

#[test]
fn both_pages_can_drive_the_other_and_only_the_other() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock, origin) = fixture();
    let tabs = choices(&app, &origin);
    let ids = [tabs[0].source.engine, tabs[1].source.engine];
    let log = Arc::new(Mutex::new(Vec::<(EngineTabId, String)>::new()));
    let writes = log.clone();
    mock.set_devtools_handler("Runtime.evaluate", move |tab, args| {
        let code = args["expression"].as_str().unwrap();
        assert_eq!(args["contextId"], tab.get() + 1000);
        let result = if code.starts_with('(') {
            json!({"version":0, "ratio":0.0})
        } else if code.contains(r#""set","#) {
            writes.lock().push((tab, code.to_owned()));
            json!(true)
        } else if code.contains(r#""wait",0,"#) {
            assert_eq!(args["awaitPromise"], true);
            json!({"version":1, "ratio":if tab == ids[0] {0.25} else {0.75}})
        } else {
            json!(null)
        };
        Ok(json!({"result":{"value":result}}))
    });
    let button = pair_button(&app, &origin);
    let response = action(&app, &origin, &button);
    app.poll_parked();
    assert_eq!(app.shown_state().splits.len(), 1, "{}", response.message);
    let log = log.lock();
    assert_eq!(log.len(), 3, "{log:?}");
    for (source, ratio) in [(0, "0.25)"), (1, "0.75)")] {
        assert!(
            log.iter()
                .any(|(id, code)| *id == ids[1 - source] && code.ends_with(ratio)),
            "{log:?}"
        );
    }
    assert!(app.fieldkit.scroll.lock().links.is_empty());
}

#[test]
fn unlink_cancels_waits_and_never_dissolves_the_split() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock, origin) = fixture();
    let waiting = Arc::new(AtomicBool::new(false));
    let gate = waiting.clone();
    mock.gate().hold(move |_| gate.load(Ordering::Acquire));
    mock.set_devtools_handler("Runtime.evaluate", move |_, args| {
        let code = args["expression"].as_str().unwrap();
        let value = if code.starts_with('(') {
            json!({"version":0, "ratio":null})
        } else {
            if code.contains(r#""wait","#) {
                waiting.store(true, Ordering::Release);
            }
            json!(null)
        };
        Ok(json!({"result":{"value":value}}))
    });
    let button = pair_button(&app, &origin);
    let result = action(&app, &origin, &button);
    let browser = app.shown_state();
    assert_eq!(browser.splits.len(), 1, "{}", result.message);
    let split = browser.splits.values().next().unwrap();
    assert!(linked(
        &app.fieldkit.scroll.lock(),
        &origin.window,
        &split.id
    ));
    let pair = app.fieldkit.scroll.lock().links[&split.id].pair.clone();
    assert!(!unlink(&app, &WindowId::new("other"), &split.id));
    for mask in 0..128 {
        let mut changed = (*browser).clone();
        let tab = Arc::make_mut(
            Arc::make_mut(&mut changed.tabs)
                .get_mut(&pair.sources[mask % 2].tab)
                .unwrap(),
        );
        if mask & 2 != 0 {
            tab.url.push_str("#other");
        }
        if mask & 4 != 0 {
            tab.page.renew();
        }
        if mask & 8 != 0 {
            tab.live.ghost_url = Some(tab.url.clone());
        }
        if mask & 16 != 0 {
            tab.profile_generation += 1;
        }
        if mask & 32 != 0 {
            tab.live.loading = true;
        }
        if mask & 64 != 0 {
            tab.live.discarded = true;
        }
        assert_eq!(pair.listed(&changed), mask < 2);
    }
    clear(&mut app.fieldkit.scroll.lock(), |_| false);
    assert!(unlink(&app, &origin.window, &split.id));
    assert!(!unlink(&app, &origin.window, &split.id));
    mock.gate().stop_holding();
    mock.gate().release_all();
    app.poll_parked();
    assert!(!linked(
        &app.fieldkit.scroll.lock(),
        &origin.window,
        &split.id
    ));
    assert!(app.shown_state().split(split.id.as_str()).is_some());
    app.dispatch_action(Action::ActivateTab {
        tab: origin.tab.clone(),
    })
    .unwrap();
    let existing = action(&app, &origin, "");
    assert_eq!(existing.rows.len(), 1);
    assert!(existing.rows[0].buttons[0].action.starts_with("link/"));
}

#[test]
fn an_old_choice_cannot_authorize_another_document() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, _, origin) = fixture();
    let button = pair_button(&app, &origin);
    let tab = choices(&app, &origin)[0].source.tab.clone();
    app.dispatch_action(Action::UpdatePage {
        tab,
        update: PageUpdate {
            loading: Some(true),
            ..PageUpdate::default()
        },
    })
    .unwrap();
    let result = action(&app, &origin, &button);
    assert!(result.rows.is_empty());
    assert!(app.fieldkit.scroll.lock().links.is_empty());
    assert!(app.shown_state().splits.is_empty());
}
