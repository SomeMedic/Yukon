use std::sync::Arc;

use super::*;
use crate::webkit::page;
use yukon_engine::{BrowserEngine, MockBrowserEngine};
use yukon_state::engines::tab_engine;
use yukon_state::model::PageEngine;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::{BrowserStore, IdGen, TabId};

const SITE: &str = "https://accounts.example";
const PRIVATE: &str = "https://accounts.example/login?private=one";

fn world() -> (BrowserStore, WindowId, ProfileId) {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 1),
        IdGen::with_launch("accounts"),
    );
    let window = normal_window(&store);
    let profile = store.snapshot().windows[&window].profile_id.clone();
    (store, window, profile)
}

fn normal_window(store: &BrowserStore) -> WindowId {
    store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: Some("https://normal.example/".into()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap()
}

fn open(store: &BrowserStore, window: &WindowId, action: &str, url: &str) -> TabId {
    let state = store.snapshot();
    let rows = accounts(&state, window, &state.windows[window].profile_id).unwrap();
    let tab = plan(&rows, action, url).unwrap();
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab,
        })
        .unwrap()
        .tab
        .unwrap()
}

fn close(store: &BrowserStore, tab: &TabId) {
    store
        .dispatch(Action::CloseTabs {
            tabs: vec![tab.clone()],
            last_closes_window: false,
        })
        .unwrap();
}

#[test]
fn separate_accounts_are_adjacent_identifiable_and_do_not_enter_ghost_or_profile_stores() {
    let (store, window, profile) = world();
    let first = open(&store, &window, "open", PRIVATE);
    let second = open(&store, &window, &format!("new:{first}"), "");
    let state = store.snapshot();
    let a = &state.tabs[&first];
    let b = &state.tabs[&second];
    assert!(
        state.windows[&window]
            .tab_ids
            .windows(2)
            .any(|pair| pair == [first.clone(), second.clone()])
    );
    assert!(a.own_title().starts_with("🔵 #1"));
    assert!(b.own_title().starts_with("🟢 #2"));
    assert_ne!(a.label(), b.label());
    assert_eq!(a.tooltip(), a.own_title());
    assert!(a.is_incognito() && b.is_incognito());
    assert_eq!(tab_engine(&state, first.as_str()), PageEngine::Webkit);
    assert_eq!(tab_engine(&state, second.as_str()), PageEngine::Webkit);
    assert_ne!(page::isolated_profile(a), page::isolated_profile(b));
    assert_ne!(page::isolated_profile(a), page::ghost_profile(&first));
    assert_ne!(page::isolated_profile(a), state.engine_profile(&profile));
    assert!(page::is_account_profile(&page::isolated_profile(a)));
    assert!(!page::is_account_profile(&page::ghost_profile(&first)));
    assert!(!state.session_json().contains("accounts.example"));
    assert!(
        !serde_json::to_string(&**a)
            .unwrap()
            .contains("accounts.example")
    );
    let rows = panel(&accounts(&state, &window, &profile).unwrap());
    assert_eq!(rows.rows.len(), 2);
    assert!(
        rows.rows
            .iter()
            .all(|row| row.title.contains(SITE) && !row.title.contains("private"))
    );
}

#[test]
fn reuse_survives_closing_the_first_tab_and_stale_actions_cannot_target_a_new_account() {
    let (store, window, profile) = world();
    let first = open(&store, &window, "open", PRIVATE);
    let action = format!("reuse:{first}");
    let sibling = open(&store, &window, &action, "");
    let key = page::account_profile(&first);
    assert_eq!(
        page::isolated_profile(&store.snapshot().tabs[&sibling]),
        key
    );
    close(&store, &first);
    let last = open(&store, &window, &action, "https://accounts.example/mail");
    let state = store.snapshot();
    assert_eq!(page::isolated_profile(&state.tabs[&last]), key);
    let rows = accounts(&state, &window, &profile).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].count, 2);
    assert!(plan(&rows, &action, "https://different.example/").is_none());
    close(&store, &sibling);
    close(&store, &last);
    assert!(
        accounts(&store.snapshot(), &window, &profile)
            .unwrap()
            .is_empty()
    );
    let replacement = open(&store, &window, "open", PRIVATE);
    let state = store.snapshot();
    assert_ne!(page::isolated_profile(&state.tabs[&replacement]), key);
    assert!(plan(&accounts(&state, &window, &profile).unwrap(), &action, "").is_none());
    assert!(state.closed.tabs.is_empty());
    assert!(!state.session_json().contains("accounts.example"));
}

#[test]
fn another_window_ordinary_tab_or_ghost_is_not_an_account_anchor() {
    let (store, window, profile) = world();
    let ordinary = store
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    let first = open(&store, &window, "open", PRIVATE);
    let ghost = store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                source: NewTabSource::Ghost,
                url: Some(PRIVATE.into()),
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    let other = normal_window(&store);
    let state = store.snapshot();
    assert_eq!(accounts(&state, &window, &profile).unwrap().len(), 1);
    assert!(
        accounts(&state, &other, &state.windows[&other].profile_id)
            .unwrap()
            .is_empty()
    );
    for (host, peer, url) in [
        (&window, &ordinary, PRIVATE),
        (&window, &ghost, PRIVATE),
        (&other, &first, PRIVATE),
        (&window, &first, "http://accounts.example"),
        (&window, &first, "https://other.example"),
    ] {
        assert!(
            store
                .dispatch(Action::NewTab {
                    window: host.clone(),
                    tab: NewTab {
                        source: NewTabSource::JoinAccount,
                        url: Some(url.into()),
                        after: Some(peer.clone()),
                        ..NewTab::default()
                    },
                })
                .is_err()
        );
    }
}

#[test]
fn malformed_input_and_missing_webkit_never_open_a_regular_page() {
    for bad in [
        "",
        "file:///bad",
        "javascript:alert(1)",
        "https://u:p@accounts.example",
    ] {
        assert!(plan(&[], "open", bad).is_none());
    }
    let (store, window, profile) = world();
    let engine: Arc<dyn BrowserEngine> = Arc::new(MockBrowserEngine::started());
    let app = AppCoordinator::new(Arc::new(store), engine, crate::CoordinatorConfig::default());
    let before = app.store().snapshot().windows[&window].tab_ids.clone();
    assert!(
        ghost::open_isolated(&app, &window, &profile, plan(&[], "open", PRIVATE).unwrap())
            .is_none()
    );
    assert_eq!(app.store().snapshot().windows[&window].tab_ids, before);
}
