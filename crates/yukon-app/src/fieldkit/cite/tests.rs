use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::executor::block_on;
use parking_lot::Mutex;
use serde_json::json;
use yukon_engine::{ContextMenuTarget, EngineEvent};
use yukon_state::actions::PageUpdate;
use yukon_state::model::TabPage;
use yukon_state::tabs::SecurityState;
use yukon_state::{Action, NewTab};

use super::*;

const URL: &str = "https://example.org/River_(Yukon)?utm_source=test&chapter=2";
const CLEAN: &str = "https://example.org/River_(Yukon)?chapter=2";

#[test]
fn citations_share_page_guards_with_highlights() {
    let profile = ProfileId::default_profile();
    let window = WindowId::new("work");
    let tab = |url: &str| Tab::new(TabId::new("doc"), window.clone(), profile.clone(), url, 1);
    for url in [
        "file:///tmp/secret",
        "javascript:alert(1)",
        "yukon://settings",
        "https://u:p@example.org/",
        "https://example.org/?%74oken=abc",
        "https://example.org/?q=a%26token%3Dabc",
        "https://example.org/%73ession/",
        "https://example.org/#token",
    ] {
        assert!(!marker::readable(&tab(url), &profile), "{url}");
    }
    for mask in 0..256 {
        let mut tab = tab(URL);
        if mask & 1 != 0 {
            tab.profile_id = ProfileId::new("other");
        }
        if mask & 2 != 0 {
            tab.profile_id = ProfileId::incognito(&window, &profile);
        }
        if mask & 4 != 0 {
            tab.live.ghost_url = Some(URL.to_owned());
        }
        if mask & 8 != 0 {
            tab.page = TabPage::ASLEEP;
        }
        if mask & 16 != 0 {
            tab.live.security = SecurityState::Dangerous;
        }
        tab.live.peek = mask & 32 != 0;
        tab.live.loading = mask & 64 != 0;
        tab.live.discarded = mask & 128 != 0;
        assert_eq!(marker::readable(&tab, &profile), mask == 0, "case {mask}");
    }
}

fn copies(app: &AppCoordinator) -> Vec<String> {
    for _ in 0..12 {
        app.pump();
        app.poll_parked();
    }
    app.take_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            crate::coordinator::ShellEffect::Copy(text) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn menu_and_compass_recheck_the_page_and_selection_before_explicit_copy() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "cite",
        crate::CoordinatorConfig {
            data_dir: Some(directory.path().to_owned()),
            ..Default::default()
        },
    );
    app.start();
    app.pump();
    let initial = app.shown_state();
    let window = initial.focus_order.first().unwrap();
    let profile = &initial.window(window.as_str()).unwrap().profile_id;
    let open = |url: Option<&str>| {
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
        app.pump();
        id
    };
    let source = open(Some(URL));
    let target = app.engine_tab(&source).unwrap();
    mock.set_committed_page(target, URL).unwrap();
    mock.set_page(target, URL, false).unwrap();
    app.dispatch_action(Action::UpdatePage {
        tab: source,
        update: PageUpdate {
            loading: Some(false),
            title: Some("River".into()),
            ..Default::default()
        },
    })
    .unwrap();
    let current = Arc::new(Mutex::new("Юкон"));
    let selected = current.clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
        let expression = params["expression"].as_str().unwrap();
        if !expression.starts_with(&format!("({SCRIPT})(")) {
            return Ok(json!({"result":{"value":null}}));
        }
        assert_eq!(id, target);
        assert_eq!(params["contextId"], id.get() + 1000);
        assert!(expression.ends_with(&format!("({})", json!(URL))));
        seen.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"result":{"value":*selected.lock()}}))
    });
    let target_menu = ContextMenuTarget::Selection("Юкон".into());
    let items = app.context_menu_items_for(target, &target_menu);
    assert_eq!(items.len(), 3);
    assert_eq!(items[2].id, crate::selection_search::SEARCH_ITEM);
    assert!(
        items[..2]
            .iter()
            .all(|i| i.replaces.is_none() && !i.id.contains("Юкон") && !i.id.contains(URL))
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let command = |index: usize, text: &str| {
        app.context_menu_command(target, &items[index].id, text, &json!({}));
        copies(&app)
    };
    assert!(command(0, "new selection").is_empty());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        app.context_menu_items_for(target, &target_menu)[0].id,
        items[0].id
    );
    let plain = command(0, "Юкон");
    assert_eq!(plain.len(), 1);
    assert!(plain[0].starts_with("«Юкон»"));
    assert!(plain[0].ends_with(CLEAN));
    *current.lock() = "changed";
    assert!(command(1, "Юкон").is_empty());
    *current.lock() = "Юкон";
    let before_reload = calls.load(Ordering::SeqCst);
    for loading in [true, false] {
        mock.emit(EngineEvent::LoadingChanged {
            tab: target,
            loading,
        });
    }
    app.pump();
    assert_ne!(
        app.context_menu_items_for(target, &target_menu)[0].id,
        items[0].id
    );
    assert!(command(0, "Юкон").is_empty());
    assert_eq!(calls.load(Ordering::SeqCst), before_reload);
    open(None);
    assert!(command(0, "Юкон").is_empty());
    let run = |action: &str| block_on(run(&app, window, profile, Tool::Cite, action, ""));
    let list = run("");
    let preview = &list.rows.last().unwrap().buttons[0].action;
    assert!(!preview.contains(URL));
    let passage = "Юкон\nКлуэйн";
    *current.lock() = passage;
    assert_eq!(run(preview).rows[1].title, passage);
    *current.lock() = "Юкон";
    let quote = run(preview);
    assert_eq!(quote.rows[0].detail, CLEAN);
    assert_eq!(quote.rows[1].title, "Юкон");
    assert!(copies(&app).is_empty());
    let markdown = &quote.rows[1].buttons[1].action;
    assert!(!markdown.contains("Юкон"));
    *current.lock() = "different";
    assert_eq!(run(markdown).message, changed());
    assert!(copies(&app).is_empty());
    *current.lock() = "Юкон";
    assert_eq!(run(markdown).message, copied());
    let pasted = copies(&app);
    assert_eq!(pasted.len(), 1);
    assert!(pasted[0].starts_with("> Юкон\n\n["));
    assert!(pasted[0].contains(&format!("](<{CLEAN}>)")));
    mock.set_committed_page(target, "https://example.org/other")
        .unwrap();
    assert_eq!(run(markdown).message, changed());
    assert!(copies(&app).is_empty());
    mock.set_committed_page(target, URL).unwrap();
    clear(&mut app.fieldkit.cite.lock(), |_| true);
    assert_eq!(run(markdown).message, changed());
    assert!(copies(&app).is_empty());
}
