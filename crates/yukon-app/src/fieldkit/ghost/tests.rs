use std::sync::Arc;

use super::*;
use yukon_engine::{BrowserEngine, MockBrowserEngine};
use yukon_state::actions::PageUpdate;
use yukon_state::engines::{
    engine_under_mode, mode_engine_for, tab_engine, typed_navigation_engine,
};
use yukon_state::model::{Orientation, PageEngine, TabPin};
use yukon_state::persistence::session::{LoadOptions, SessionData, session_from_doc};
use yukon_state::settings::EngineMode;
use yukon_state::{BrowserState, BrowserStore, IdGen};
use yukon_sync::adapters::{pinned::open_tabs, tabs::device_tabs_value};

const PRIVATE: &str = "https://ghost.example/private?secret=phrase";
const NORMAL: &str = "https://ordinary.example/";

fn fixture() -> (BrowserStore, WindowId, ProfileId) {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 1),
        IdGen::with_launch("ghost"),
    );
    let win = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: Some(NORMAL.to_owned()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let profile = store.snapshot().windows[&win].profile_id.clone();
    (store, win, profile)
}

fn ghost(window: &WindowId, url: &str) -> Action {
    Action::NewTab {
        window: window.clone(),
        tab: NewTab {
            url: Some(url.into()),
            source: NewTabSource::Ghost,
            ..NewTab::default()
        },
    }
}

#[test]
fn typed_addresses_allow_web_pages_only() {
    assert_eq!(
        address("example.org").as_deref(),
        Some("https://example.org/")
    );
    assert_eq!(
        address("http://localhost:8080/").as_deref(),
        Some("http://localhost:8080/")
    );
    for bad in [
        "",
        "file:///secret",
        "javascript:alert(1)",
        "chrome://version",
        "https://user:secret@a.test",
        "mailto:user@example.com",
        "http://a.test/\nprivate",
        "https://a.test\\@evil.test",
        "data:text/html,hello",
        "about:blank",
        "https://",
        "http:host",
    ] {
        assert_eq!(address(bad), None, "{bad}");
    }
}

#[test]
fn every_mode_routes_ghosts_to_separate_private_webkit_pages() {
    let (store, window, profile) = fixture();
    let first = store
        .dispatch(ghost(&window, PRIVATE))
        .unwrap()
        .tab
        .unwrap();
    let second = store
        .dispatch(ghost(&window, PRIVATE))
        .unwrap()
        .tab
        .unwrap();
    let state = store.snapshot();
    assert_eq!(state.active_tab(window.as_str()).unwrap().id, second);
    assert_eq!(state.windows[&window].kind, WindowKind::Main);
    assert_eq!(state.tabs[&first].profile_id, profile);
    assert_ne!(
        page::private_base(&page::ghost_profile(&first)),
        page::private_base(&page::ghost_profile(&second))
    );
    assert_ne!(
        page::private_base(&page::ghost_profile(&first)),
        page::private_base(&state.engine_profile(&profile))
    );
    for mode in [
        EngineMode::Automatic,
        EngineMode::Chromium,
        EngineMode::Webkit,
    ] {
        let mut state = (*state).clone();
        Arc::make_mut(&mut state.settings).engine_mode = mode;
        let tab = &state.tabs[&first];
        assert!(tab.is_ghost() && tab.is_incognito() && !tab.shows_new_tab());
        assert_eq!(
            engine_under_mode(&state, &state.settings, tab),
            PageEngine::Webkit
        );
        assert_eq!(tab_engine(&state, first.as_str()), PageEngine::Webkit);
        for url in [
            NORMAL,
            PRIVATE,
            "chrome://settings",
            "https://chromewebstore.google.com/",
        ] {
            assert_eq!(
                typed_navigation_engine(&state, tab, url),
                PageEngine::Webkit
            );
            assert_eq!(mode_engine_for(&state, tab, url), Some(PageEngine::Webkit));
        }
    }
}

#[test]
fn ghost_navigation_never_reaches_regular_snapshots_history_sync_or_recovery() {
    let (store, window, profile) = fixture();
    let old = store
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    let id = store
        .dispatch(ghost(&window, PRIVATE))
        .unwrap()
        .tab
        .unwrap();
    let redirected = "https://redirect.example/secret";
    store
        .dispatch(Action::Navigate {
            tab: id.clone(),
            input: redirected.to_owned(),
        })
        .unwrap();
    store
        .dispatch(Action::UpdatePage {
            tab: id.clone(),
            update: PageUpdate {
                title: Some("Private title".into()),
                url: Some(redirected.into()),
                favicon: Some(Some("private icon".into())),
                ..PageUpdate::default()
            },
        })
        .unwrap();
    let state = store.snapshot();
    let listed = &state.tabs[&id];
    assert_eq!(listed.live.ghost_url.as_deref(), Some(redirected));
    assert!(listed.live.navigation.is_none());
    assert!(!crate::tab_pictures::may_picture(&state, &id));
    assert!(!open_tabs::regular_open_tab(
        &state,
        listed,
        &HashSet::new()
    ));
    for private in [false, true] {
        use crate::plugins::v3::host::{browser, state as plugin_state};
        assert!(!browser::visible_tabs(&state, private).contains_key(id.as_str()));
        assert!(browser::active_tab(&state, private).is_none());
        let snapshot = plugin_state::state_snapshot(&state, private, None);
        let layout = plugin_state::window_layout(&state, Some(window.as_str()), private).unwrap();
        for row in [snapshot, layout] {
            assert!(!row.to_string().contains(id.as_str()));
        }
    }
    let devices = device_tabs_value(&state, &profile, "desktop");
    assert!(devices.to_string().contains(NORMAL));
    let json = state.session_json();
    let doc = state.to_session_value();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap(),
        doc
    );
    for saved in [
        json,
        devices.to_string(),
        serde_json::to_string(&listed.snapshot()).unwrap(),
        serde_json::to_string(&**listed).unwrap(),
    ] {
        for marker in [
            "ghost.example",
            "redirect.example",
            "Private title",
            "private icon",
        ] {
            assert!(!saved.contains(marker));
        }
    }
    let (data, _) = session_from_doc(doc.as_object().unwrap().clone(), LoadOptions::default());
    let restored = BrowserState::from_session(data, 10);
    assert!(!restored.tabs.contains_key(&id));
    assert!(restored.tabs.contains_key(&old));
    assert_eq!(restored.active_tab(window.as_str()).unwrap().id, old);
    for action in [
        Action::DuplicateTab {
            tab: id.clone(),
            background: false,
        },
        Action::SetEngine {
            tab: id.clone(),
            engine: Some(PageEngine::Chromium),
        },
        Action::MovePage {
            tab: id.clone(),
            engine: PageEngine::Chromium,
        },
        Action::SplitTabs {
            tabs: vec![old, id.clone()],
            orientation: Orientation::Horizontal,
        },
        Action::SetPin {
            tab: id.clone(),
            pin: Some(TabPin::Row),
        },
        Action::GroupTabs {
            tabs: vec![id.clone()],
            name: "test".into(),
            pinned: true,
        },
        Action::NewTab {
            window,
            tab: NewTab {
                opener: Some(id.clone()),
                url: Some(NORMAL.into()),
                ..NewTab::default()
            },
        },
    ] {
        assert!(store.dispatch(action).is_err());
    }
    store
        .dispatch(Action::CloseTabs {
            tabs: vec![id.clone()],
            last_closes_window: false,
        })
        .unwrap();
    let state = store.snapshot();
    assert!(!state.tabs.contains_key(&id));
    assert!(state.closed.tabs.is_empty());
    assert!(state.closed.cleaned_tabs.is_empty());
    assert!(
        state
            .history_of(&profile)
            .is_none_or(|history| history.get(redirected).is_none())
    );
}

#[test]
fn ghost_does_not_follow_other_windows_or_enter_closed_windows() {
    let (store, window, profile) = fixture();
    let id = store
        .dispatch(ghost(&window, PRIVATE))
        .unwrap()
        .tab
        .unwrap();
    let other = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: Some(NORMAL.to_owned()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let mut state = (*store.snapshot()).clone();
    Arc::make_mut(&mut state.settings).share_tabs_across_windows = true;
    assert!(!yukon_state::tab_share::tabs_handed_over(&state, &window).contains(&id));
    assert!(
        yukon_state::tab_share::command_bar_tabs(&state, &profile, &other)
            .iter()
            .all(|t| t.id != id)
    );
    store.dispatch(Action::CloseWindow { window }).unwrap();
    let state = store.snapshot();
    assert!(!state.tabs.contains_key(&id));
    let saved = state.session_json();
    assert!(!saved.contains("ghost.example"));
    assert!(!saved.contains("Ghost Tab"));
}

#[test]
fn mock_engine_never_gets_a_ghost_page() {
    let (store, window, profile) = fixture();
    let engine: Arc<dyn BrowserEngine> = Arc::new(MockBrowserEngine::started());
    let app = AppCoordinator::new(Arc::new(store), engine, crate::CoordinatorConfig::default());
    assert!(open(&app, &window, &profile, PRIVATE.into()).is_none());
    assert!(
        !app.store()
            .snapshot()
            .tabs
            .values()
            .any(|tab| tab.is_ghost())
    );
    let tab = app
        .dispatch_quietly(ghost(&window, PRIVATE))
        .unwrap()
        .tab
        .unwrap();
    app.reconcile();
    assert!(app.engine_tab(&tab).is_none());
}
