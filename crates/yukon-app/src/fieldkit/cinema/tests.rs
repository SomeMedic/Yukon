use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::executor::block_on;
use serde_json::json;
use yukon_engine::MockBrowserEngine;
use yukon_state::actions::PageUpdate;
use yukon_state::model::Orientation;
use yukon_state::{Action, NewTab};

use super::*;

const URL: &str = "https://cinema.example.test/watch?token=private#resume";
const PLAYER: Player = [1200, 1700, 6500, 5800];

#[test]
fn the_only_page_reply_is_a_nonempty_rectangle_inside_the_viewport() {
    for invalid in [
        json!(null),
        json!(false),
        json!([1, 2, 3]),
        json!([1, 2, 3, 4, "private"]),
        json!(["1", 2, 3, 4]),
        json!([0, 1.5, 3, 4]),
        json!([0, -1, 3, 4]),
        json!([0, 0, 0, 1000]),
        json!([0, 0, 300, 0]),
        json!([9000, 0, 1001, 10]),
        json!([0, 9999, 10, 2]),
        json!([65535, 0, 20, 200]),
        json!([0, 1, 20, 65535]),
    ] {
        assert_eq!(decode(invalid), None);
    }
    for rect in [PLAYER, [0, 0, 10000, 10000], [300, 1800, 9700, 8200]] {
        assert_eq!(decode(json!(rect)), Some(rect));
    }
}

fn fixture() -> (Arc<AppCoordinator>, Arc<MockBrowserEngine>, Request) {
    let (app, mock) = crate::coordinator::tests::plain_app();
    let window = app.shown_state().focus_order[0].clone();
    let tab = app
        .dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(URL.to_owned()),
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    app.reconcile();
    app.pump();
    let engine = app.engine_tab(&tab).unwrap();
    mock.set_committed_page(engine, URL).unwrap();
    mock.set_page(engine, URL, false).unwrap();
    app.dispatch_action(Action::UpdatePage {
        tab: tab.clone(),
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    let view = app.engine().unwrap().native_view_handle(engine).unwrap();
    let token = view.handle().token();
    app.keep_page_view(engine, view);
    app.note_pages_on_screen(&window, vec![token]);
    let state = app.shown_state();
    let request = Request {
        generation: app.fieldkit.generation(),
        navigation: state.tabs[&tab].page.nav_seq,
        origin: Origin {
            profile: state.tabs[&tab].profile_id.clone(),
            window,
            tab,
        },
        tool: Tool::Cinema,
        action: String::new(),
        input: String::new(),
    };
    (app, mock, request)
}

#[test]
fn the_probe_reads_only_the_presented_document_in_an_isolated_world() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock, mut request) = fixture();
    let engine = app.engine_tab(&request.origin.tab).unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
        let expression = params["expression"].as_str().unwrap();
        assert_eq!(id, engine);
        assert_eq!(params["contextId"], id.get() + 1000);
        assert!(expression.starts_with(&format!("({SCRIPT})(")));
        assert!(expression.ends_with(r#"("https://cinema.example.test")"#));
        assert!(!expression.contains("token=private"));
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"result":{"value":PLAYER}}))
    });
    let panel = block_on(run(&app, &request));
    assert_eq!(panel.video, Some(PLAYER));
    assert_eq!(panel.rows[0].buttons[0].action, "cinema:enter");
    assert!(!format!("{panel:?}").contains("token=private"));
    request.action = "cinema:enter".into();
    assert!(block_on(run(&app, &request)).video.is_none());
    request.action.clear();
    assert!(source(&app, &request.origin, request.navigation.wrapping_add(1)).is_none());
    app.note_pages_on_screen(&request.origin.window, vec![]);
    let unavailable = block_on(run(&app, &request));
    assert_eq!(unavailable.video, None);
    assert_eq!(unavailable.rows[0].buttons[0].action, "");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_same_url_reload_invalidates_an_inflight_sample_and_split_view_stops_sampling() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock, request) = fixture();
    let origin = &request.origin;
    let engine = app.engine_tab(&origin.tab).unwrap();
    mock.set_devtools_handler("Runtime.evaluate", |_, _| {
        Ok(json!({"result":{"value":PLAYER}}))
    });
    assert_eq!(
        block_on(read(&app, origin, request.navigation)),
        Some(PLAYER)
    );
    mock.gate().hold(|_| true);
    block_on(async {
        let mut pending = std::pin::pin!(read(&app, origin, request.navigation));
        assert!(futures::poll!(pending.as_mut()).is_pending());
        mock.set_committed_page(engine, URL).unwrap();
        mock.gate().stop_holding();
        assert_eq!(mock.gate().release_all(), 1);
        assert_eq!(pending.await, None);
    });
    assert_eq!(
        block_on(read(&app, origin, request.navigation)),
        Some(PLAYER)
    );
    let other = app
        .dispatch_action(Action::NewTab {
            window: origin.window.clone(),
            tab: NewTab::default(),
        })
        .unwrap()
        .tab
        .unwrap();
    app.dispatch_action(Action::SplitTabs {
        tabs: vec![origin.tab.clone(), other],
        orientation: Orientation::Horizontal,
    })
    .unwrap();
    app.dispatch_action(Action::ActivateTab {
        tab: origin.tab.clone(),
    })
    .unwrap();
    assert!(app.shown_state().split_of(origin.tab.as_str()).is_some());
    assert!(source(&app, origin, request.navigation).is_none());
}
