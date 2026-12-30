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
fn tools_require_the_active_tab_and_its_own_ordinary_profile() {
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
    let state = store.snapshot();
    let tab = state.active_tab(window.as_str()).unwrap();
    let origin = Origin {
        window: window.clone(),
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    };
    assert!(!tab.shows_new_tab());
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
        navigation: app.shown_state().tabs[&origin.tab].page.nav_seq,
        origin: origin.clone(),
        generation: home.generation,
        tool,
        action: String::new(),
        input: String::new(),
    };
    let stale = t("Reopen this tool from the compass.");
    for tool in [
        Tool::Timeline,
        Tool::Tiles,
        Tool::Radar,
        Tool::Trail,
        Tool::Find,
        Tool::Ghost,
        Tool::Snapshots,
        Tool::Accounts,
        Tool::Benches,
        Tool::Branch,
        Tool::Islands,
        Tool::Parking,
        Tool::Scroll,
        Tool::Stack,
    ] {
        let mut response = app.fieldkit_request(request(tool));
        let panel = response.try_recv().unwrap().unwrap();
        assert_ne!(panel.message, stale, "{tool:?}");
        assert!(
            !panel.message.is_empty() || !panel.rows.is_empty(),
            "{tool:?}"
        );
    }
    let mut previous = request(Tool::Json);
    previous.navigation = previous.navigation.wrapping_add(1);
    assert!(!app.accepts_tool(&previous));
    assert_eq!(
        app.fieldkit_request(previous)
            .try_recv()
            .unwrap()
            .unwrap()
            .message,
        stale
    );
    app.held_windows.lock().insert(origin.window.clone());
    let expect_stale = |tool| {
        let response = app
            .fieldkit_request(request(tool))
            .try_recv()
            .unwrap()
            .unwrap();
        assert_eq!(response.message, stale, "{tool:?}");
        assert!(response.rows.is_empty());
        assert!(response.previews.is_empty() && response.prompt.is_none());
    };
    let additions = [
        Tool::Cite,
        Tool::Localhost,
        Tool::Environments,
        Tool::Responsive,
        Tool::Diff,
        Tool::Json,
        Tool::Requests,
        Tool::Assets,
        Tool::Privacy,
        Tool::Permissions,
        Tool::Cleaner,
    ];
    expect_stale(Tool::Find);
    for tool in additions {
        expect_stale(tool);
    }
    app.held_windows.lock().clear();
    app.fieldkit.clear(|_| true);
    expect_stale(Tool::Timeline);
    for tool in additions {
        expect_stale(tool);
    }
}

#[test]
fn parking_removes_the_same_tab_from_stack_and_branch_sources_through_the_ui_host() {
    use yukon_ui::UiHost;
    let _scope = crate::control_scope::ControlScope::isolated();
    let world = crate::tab_lifecycle::tests::World::new(2);
    let app = &world.app;
    let original = app.store().snapshot();
    let tab = &original.tabs[&world.hidden[0]];
    let window = tab.window_id.clone();
    let home = app
        .dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab::default(),
        })
        .unwrap()
        .tab
        .unwrap();
    app.reconcile();
    let origin = Origin {
        window,
        profile: tab.profile_id.clone(),
        tab: home,
    };
    let command = |tool, action: &str| {
        let request = Request {
            navigation: app.shown_state().tabs[&origin.tab].page.nav_seq,
            origin: origin.clone(),
            generation: app.fieldkit_home(&origin).generation,
            tool,
            action: action.to_owned(),
            input: String::new(),
        };
        app.fieldkit_request(request).try_recv().unwrap().unwrap()
    };
    let before = command(Tool::Stack, "all:0");
    let old_card = before
        .cards
        .iter()
        .find(|c| c.site == "hidden-0.example")
        .unwrap();
    let branch_offers = || {
        command(Tool::Branch, "")
            .rows
            .iter()
            .any(|row| row.detail.contains("hidden-0.example"))
    };
    assert!(branch_offers());
    let choices = command(Tool::Parking, "");
    let park = choices
        .rows
        .iter()
        .find(|row| row.detail == tab.url)
        .unwrap();
    let after = command(Tool::Parking, &park.buttons[0].action);
    let parked = after
        .rows
        .iter()
        .find(|row| row.parked && row.detail == tab.url)
        .unwrap();
    assert!(!branch_offers());
    let reduced = command(Tool::Stack, &old_card.action);
    assert_eq!(reduced.cards.len() + 1, before.cards.len());
    assert!(reduced.cards.iter().all(|c| c.site != old_card.site));
    assert!(valid(&app.shown_state(), &origin));
    let _ = app
        .fieldkit_request(Request {
            navigation: app.shown_state().tabs[&origin.tab].page.nav_seq,
            origin: origin.clone(),
            generation: app.fieldkit_home(&origin).generation,
            tool: Tool::Parking,
            action: parked.buttons[0].action.clone(),
            input: String::new(),
        })
        .try_recv();
    let state = app.shown_state();
    assert_eq!(
        state
            .view_tabs(origin.window.as_str(), Some(&origin.profile))
            .iter()
            .filter(|page| page.url == tab.url)
            .count(),
        1
    );
}
