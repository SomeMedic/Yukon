use super::*;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::{BrowserStore, IdGen, NewTab, ProfileId, WindowId};

#[test]
fn only_bounded_regular_web_addresses_are_accepted() {
    for bad in [
        "file:///tmp/secret",
        "about:blank",
        "yukon://history",
        "https://alice:secret@example.org",
        "https://user@example.org",
        "http://example.org/a\nb",
        "javascript:alert(1)",
        "data:text/html,abc",
        " https://example.org",
        "http://",
        "http:some-site",
        "https://x\\@evil.test",
    ] {
        assert!(!safe_url(bad), "{bad}");
    }
    assert!(!safe_url(&format!(
        "https://example.org/{}",
        "a".repeat(8192)
    )));
    assert!(safe_url("https://example.org/путь?x=y#z"));
    assert!(safe_url("http://localhost:8000/"));
}

#[test]
fn home_commands_require_the_active_tab_and_its_own_ordinary_profile() {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("tools"),
    );
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: Some("https://example.org/".into()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab::default(),
        })
        .unwrap();
    let state = store.snapshot();
    let tab = state.active_tab(window.as_str()).unwrap();
    let origin = Origin {
        window: window.clone(),
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    };
    assert!(valid(&state, &origin));
    assert!(!valid(
        &state,
        &Origin {
            profile: ProfileId::new("different"),
            ..origin.clone()
        }
    ));
    assert!(!valid(
        &state,
        &Origin {
            window: WindowId::new("different"),
            ..origin.clone()
        }
    ));
    store
        .dispatch(Action::NewTab {
            window,
            tab: NewTab::default(),
        })
        .unwrap();
    assert!(!valid(&store.snapshot(), &origin));
}

#[test]
fn stale_panels_cannot_survive_a_clear() {
    let kit = Kit::default();
    let before = kit.generation();
    kit.clear(|_| true);
    assert_ne!(before, kit.generation());
    assert!(!watch::active(&kit.watch.lock()));
}

#[test]
fn ordinary_home_dispatches_every_tool_and_rejects_stale_requests() {
    use std::sync::Arc;
    use yukon_engine::MockBrowserEngine;
    use yukon_ui::UiHost;

    let _scope = crate::control_scope::ControlScope::isolated();
    let store = Arc::new(BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("tool-dispatch"),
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
    let home = app.fieldkit_home(&origin);
    let request = |tool| Request {
        origin: origin.clone(),
        generation: home.generation,
        tool,
        action: String::new(),
        input: String::new(),
    };
    let stale = t("Reopen this tool from a new tab.");
    for tool in [
        Tool::Timeline,
        Tool::Tiles,
        Tool::Radar,
        Tool::Trail,
        Tool::Find,
        Tool::Ghost,
        Tool::Snapshots,
    ] {
        let mut response = app.fieldkit_request(request(tool));
        let panel = response.try_recv().unwrap().unwrap();
        assert_ne!(panel.message, stale, "{tool:?}");
        assert!(
            !panel.message.is_empty() || !panel.rows.is_empty(),
            "{tool:?}"
        );
    }
    app.held_windows.lock().insert(origin.window.clone());
    let hidden = app
        .fieldkit_request(request(Tool::Find))
        .try_recv()
        .unwrap()
        .unwrap();
    assert_eq!(hidden.message, stale);
    assert!(hidden.rows.is_empty());
    app.held_windows.lock().clear();
    app.fieldkit.clear(|_| true);
    let rejected = app
        .fieldkit_request(request(Tool::Timeline))
        .try_recv()
        .unwrap()
        .unwrap();
    assert_eq!(rejected.message, stale);
    assert!(rejected.rows.is_empty());
}
