use super::*;
use futures::executor::block_on;
use std::sync::Arc;
use yukon_state::{NewTab, TabId, actions::PageUpdate};

fn fixture() -> (Arc<AppCoordinator>, Origin, TabId) {
    let (app, _mock) = crate::coordinator::tests::plain_app();
    let state = app.shown_state();
    let window = state.focus_order[0].clone();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
    let new_tab = |url: Option<&str>| {
        let id = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: url.map(str::to_string),
                    ..NewTab::default()
                },
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        id
    };
    let page = new_tab(Some("https://capture.test/image?private=secret"));
    let tab = new_tab(None);
    app.dispatch_action(Action::UpdatePage {
        tab: page.clone(),
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    (
        app,
        Origin {
            window,
            profile,
            tab,
        },
        page,
    )
}

fn panel(app: &AppCoordinator, origin: &Origin, tool: Tool, action: &str) -> Panel {
    block_on(run(app, &origin.window, &origin.profile, tool, action, ""))
}

#[test]
fn only_live_pages_in_the_same_window_and_profile_are_eligible() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    let state = app.shown_state();
    let source = state.tab(page.as_str()).unwrap();
    let mut tab = source.as_ref().clone();
    tab.live.peek = true;
    assert!(target(&app, &state, &origin, &tab).is_none());
    tab.live.peek = false;
    tab.live.loading = true;
    assert!(target(&app, &state, &origin, &tab).is_none());
    tab.live.loading = false;
    tab.window_id = WindowId::new("other");
    assert!(target(&app, &state, &origin, &tab).is_none());
    tab.window_id = origin.window.clone();
    tab.profile_id = ProfileId::new("other-profile");
    assert!(target(&app, &state, &origin, &tab).is_none());
    assert!(
        target(
            &app,
            &state,
            &origin,
            state.tab(origin.tab.as_str()).unwrap()
        )
        .is_none()
    );
    assert_eq!(
        target(&app, &state, &origin, source).is_some(),
        crate::capture::captures_frames(&source.url)
    );
}

#[test]
fn the_picker_does_not_expose_a_query_or_accept_an_outdated_target() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    if !crate::capture::captures_frames("https://capture.test/") {
        return;
    }
    for tool in [Tool::Shot, Tool::Ocr] {
        let picked = panel(&app, &origin, tool, "");
        assert_eq!(picked.rows.len(), 1);
        assert!(!format!("{picked:?}").contains("secret"));
    }
    let previous = panel(&app, &origin, Tool::Shot, "").rows[0].buttons[0]
        .action
        .clone();
    app.dispatch_action(Action::UpdatePage {
        tab: page,
        update: PageUpdate {
            loading: Some(true),
            ..Default::default()
        },
    })
    .unwrap();
    let stale = panel(&app, &origin, Tool::Shot, &previous);
    assert!(!stale.message.is_empty());
    assert_eq!(
        app.shown_state()
            .active_tab(origin.window.as_str())
            .unwrap()
            .id,
        origin.tab
    );
    assert!(app.capture_shown_in(&origin.window).is_none());
}

#[test]
fn picking_a_current_page_activates_it_for_both_capture_tools() {
    if !crate::capture::captures_frames("https://capture.test/") {
        return;
    }
    let _scope = crate::control_scope::ControlScope::isolated();
    for tool in [Tool::Shot, Tool::Ocr] {
        let (app, origin, page) = fixture();
        let choice = panel(&app, &origin, tool, "");
        let button = &choice.rows[0].buttons[0].action;
        let result = panel(&app, &origin, tool, button);
        assert!(result.dismiss, "{}", result.message);
        assert_eq!(
            app.shown_state()
                .active_tab(origin.window.as_str())
                .unwrap()
                .id,
            page,
        );
        assert!(app.queued_jobs() > 0);
    }
}

#[test]
fn both_capture_modes_dismiss_the_compass_when_the_source_is_already_active() {
    if !crate::capture::captures_frames("https://capture.test/") {
        return;
    }
    let _scope = crate::control_scope::ControlScope::isolated();
    for tool in [Tool::Shot, Tool::Ocr] {
        let (app, mut origin, page) = fixture();
        app.dispatch_action(Action::ActivateTab { tab: page.clone() })
            .unwrap();
        origin.tab = page;
        let choice = panel(&app, &origin, tool, "");
        assert!(!choice.dismiss);
        assert!(!panel(&app, &origin, tool, "select/invalid").dismiss);
        let picked = panel(&app, &origin, tool, &choice.rows[0].buttons[0].action);
        assert!(picked.dismiss, "{}", picked.message);
    }
}

#[test]
fn the_requested_page_must_be_presented_in_the_right_window_before_capture() {
    if !crate::capture::captures_frames("https://capture.test/") {
        return;
    }
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    let state = app.shown_state();
    let key = target(&app, &state, &origin, state.tab(page.as_str()).unwrap()).unwrap();
    let pending = Pending {
        origin: origin.clone(),
        page: page.clone(),
        key,
        mode: CaptureMode::Shot,
    };
    let engine = app.engine_tab(&page).unwrap();
    let view = app.engine().unwrap().native_view_handle(engine).unwrap();
    let token = view.handle().token();
    app.keep_page_view(engine, view);
    assert_eq!(pending.stage(&app, false), Stage::Cancel);
    app.dispatch_action(Action::ActivateTab { tab: page.clone() })
        .unwrap();
    assert_eq!(pending.stage(&app, false), Stage::Wait);
    assert_eq!(pending.stage(&app, true), Stage::Failed);
    let wait = || {
        app.bridge
            .lock()
            .leaving_pages
            .await_page(&origin.window, &page)
    };
    let (old_id, mut old) = wait();
    let (_, mut ready) = wait();
    assert!(old.try_recv().is_err());
    app.bridge
        .lock()
        .leaving_pages
        .forget_page(&origin.window, old_id);
    app.note_pages_on_screen(&WindowId::new("other"), vec![token]);
    app.note_pages_on_screen(&origin.window, vec![]);
    assert_eq!(ready.try_recv().unwrap(), None);
    assert_eq!(pending.stage(&app, false), Stage::Wait);
    app.note_pages_on_screen(&origin.window, vec![token]);
    assert_eq!(ready.try_recv().unwrap(), Some(()));
    assert_eq!(pending.stage(&app, false), Stage::Start);
    app.note_pages_on_screen(&origin.window, vec![]);
    let (id, mut timeout) = wait();
    app.bridge
        .lock()
        .leaving_pages
        .forget_page(&origin.window, id);
    assert!(timeout.try_recv().is_err());
    let (_, mut canceled) = wait();
    app.dispatch_action(Action::ActivateTab { tab: origin.tab })
        .unwrap();
    app.note_pages_on_screen(&origin.window, vec![token]);
    assert!(canceled.try_recv().is_err());
    assert_eq!(pending.stage(&app, false), Stage::Cancel);
    app.dispatch_action(Action::ActivateTab { tab: page.clone() })
        .unwrap();
    app.dispatch_action(Action::UpdatePage {
        tab: page,
        update: PageUpdate {
            loading: Some(true),
            ..Default::default()
        },
    })
    .unwrap();
    assert_eq!(pending.stage(&app, false), Stage::Failed);
}
