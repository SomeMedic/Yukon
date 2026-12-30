use super::*;
use std::sync::Arc;

use crate::control_scope::ControlScope;
use crate::tab_lifecycle::tests::World;
use futures::executor::block_on;
use serde_json::json;
use yukon_state::WindowId;
use yukon_ui::fieldkit::{LockScope, Origin, Tool};

fn request(app: &AppCoordinator, front: &TabId) -> Request {
    let state = app.shown_state();
    let tab = &state.tabs[front];
    Request {
        navigation: tab.page.nav_seq,
        origin: Origin {
            window: tab.window_id.clone(),
            profile: tab.profile_id.clone(),
            tab: tab.id.clone(),
        },
        tool: Tool::Spatial,
        action: String::new(),
        generation: app.fieldkit.generation(),
        input: String::new(),
    }
}

fn tab(url: &str) -> Tab {
    Tab::new(
        TabId::new("tab"),
        WindowId::new("window"),
        ProfileId::default_profile(),
        url,
        7,
    )
}

#[test]
fn document_cards_are_classified_from_the_address_and_never_repeat_private_paths() {
    for address in [
        "https://docs.example/paper.PDF?token=private#page=8",
        "https://docs.example/slides.pptx",
        "https://docs.google.com/document/d/hidden/edit",
        "https://docs.google.com/spreadsheets/d/hidden/edit",
        "file:///C:/Users/hidden/Guide%20Book.pdf",
    ] {
        let mut source = tab(address);
        source.title = address.into();
        let card = describe(&source).unwrap();
        assert_eq!(card.kind, SpatialKind::Document);
        for secret in ["token", "private", "hidden", "#", "://", "Users"] {
            assert!(!format!("{card:?}").contains(secret), "{card:?}");
        }
    }
    for address in [
        "https://docs.google.com.evil.test/document/d/",
        "https://example.test/download?name=file.pdf",
        "https://example.test/guide.pdf/index.html",
        "https://example.test/",
        "",
    ] {
        assert_eq!(describe(&tab(address)).unwrap().kind, SpatialKind::Tab);
    }
    for address in [
        "file:///C:/unwanted.txt.exe",
        "file://untrusted/share/paper.pdf",
        "https://alice:password@example.test/paper.pdf",
        "yukon://settings/passwords",
        "javascript:alert(1)",
        "data:application/pdf;base64,eg==",
    ] {
        assert!(describe(&tab(address)).is_none());
    }
    assert_eq!(label(" \nPlan\u{202e}\tA  "), "Plan A");
    assert_eq!(label(&"я".repeat(9000)).chars().count(), 140);
}

#[test]
fn only_the_exact_regular_tab_can_be_activated_even_if_its_identifier_was_reused() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let base = app.shown_state();
    let mut go = request(app, &world.front);
    let id = &world.hidden[0];
    go.action = token(&base.tabs[id]);
    assert_eq!(&target(&base, &go).unwrap().id, id);
    for mask in 1..256 {
        let mut state = (*base).clone();
        let item = Arc::make_mut(Arc::make_mut(&mut state.tabs).get_mut(id).unwrap());
        if mask & 1 != 0 {
            item.page.nav_seq += 1;
        }
        if mask & 2 != 0 {
            item.profile_generation += 1;
        }
        if mask & 4 != 0 {
            item.created_at += 1;
        }
        if mask & 8 != 0 {
            item.live.peek = true;
        }
        if mask & 16 != 0 {
            item.live.ghost_url = Some(item.url.clone());
        }
        if mask & 32 != 0 {
            item.profile_id = ProfileId::new("other");
        }
        if mask & 64 != 0 {
            item.url.push_str("#another");
        }
        if mask & 128 != 0 {
            item.live.security = SecurityState::Dangerous;
        }
        assert!(target(&state, &go).is_none(), "{mask}");
    }
    let before = base.tabs.len();
    let mut stale = request(app, &world.front);
    stale.action = go.action.clone();
    stale.navigation = stale.navigation.wrapping_add(1);
    assert!(!block_on(run(app, &stale)).dismiss);
    assert!(block_on(run(app, &go)).dismiss);
    let after = app.shown_state();
    assert_eq!(after.tabs.len(), before);
    assert_eq!(&after.active_tab(go.origin.window.as_str()).unwrap().id, id);
    assert!(!block_on(run(app, &go)).dismiss);
}

#[test]
fn other_windows_are_focusable_but_held_windows_never_enter_the_map() {
    let _scope = ControlScope::isolated();
    let world = World::new(0);
    let app = &world.app;
    let mut go = request(app, &world.front);
    let other = app
        .store()
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(go.origin.profile.clone()),
            frame: None,
            url: Some("https://mountains.example/trail".to_owned()),
        })
        .unwrap()
        .window
        .unwrap();
    app.store()
        .dispatch(Action::FocusWindow {
            window: go.origin.window.clone(),
        })
        .unwrap();
    go.action = token(app.shown_state().active_tab(other.as_str()).unwrap());
    assert!(target(&app.shown_state(), &go).is_some());
    app.held_windows.lock().insert(other.clone());
    assert!(target(&app.shown_state(), &go).is_none());
    assert!(!block_on(run(app, &go)).dismiss);
    app.held_windows.lock().remove(&other);
    assert!(block_on(run(app, &go)).dismiss);
    assert_eq!(app.shown_state().focus_order.first(), Some(&other));
}

#[test]
fn locked_sites_hide_associated_saved_items_and_stale_targets() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let initial = app.shown_state();
    let mut go = request(app, &world.front);
    let window = go.origin.window.clone();
    go.action = token(&initial.tabs[&world.front]);
    assert!(app.seed_private_lock(&window, LockScope::Tab));
    app.store()
        .dispatch(Action::ActivateTab {
            tab: world.hidden[0].clone(),
        })
        .unwrap();
    let mut current = request(app, &world.hidden[0]);
    current.action = go.action;
    assert!(!block_on(run(app, &current)).dismiss);
    let library = Library {
        partial: false,
        items: vec![
            Saved {
                title: "hidden text".into(),
                site: "https://front.example".into(),
                reference: Reference::Note(Uuid::new_v4()),
            },
            Saved {
                title: "hidden document".into(),
                site: "https://front.example".into(),
                reference: Reference::Snapshot(Uuid::new_v4()),
            },
            Saved {
                title: "visible".into(),
                site: "https://elsewhere.test".into(),
                reference: Reference::Note(Uuid::new_v4()),
            },
        ],
    };
    let map = panel(&app.shown_state(), &current.origin.profile, library);
    assert!(map.spatial.iter().any(|item| item.title == "visible"));
    assert!(!format!("{map:?}").contains("front.example"));
    assert!(
        !map.spatial
            .iter()
            .any(|item| item.title.starts_with("hidden "))
    );
    assert!(app.seed_private_lock(&window, LockScope::Workspace));
    let blocked = block_on(run(app, &request(app, &world.hidden[0])));
    assert!(blocked.spatial.is_empty());
}

#[test]
fn selecting_the_open_half_of_a_protected_split_cannot_reveal_its_neighbour() {
    let _scope = ControlScope::isolated();
    let world = World::new(2);
    let app = &world.app;
    let before = app.shown_state();
    let window = &before.tabs[&world.front].window_id;
    let other = &world.hidden[0];
    assert!(app.seed_private_lock(window, LockScope::Tab));
    app.store()
        .dispatch(Action::SplitTabs {
            tabs: vec![world.front.clone(), other.clone()],
            orientation: yukon_state::model::Orientation::Vertical,
        })
        .unwrap();
    app.store()
        .dispatch(Action::ActivateTab {
            tab: world.hidden[1].clone(),
        })
        .unwrap();
    let mut go = request(app, &world.hidden[1]);
    let state = app.shown_state();
    assert!(state.split_of(other.as_str()).is_some());
    assert!(!app.private_tab_locked(other));
    assert!(!accessible(&state, other));
    let map = block_on(run(app, &go));
    go.action = token(&state.tabs[other]);
    assert!(!map.spatial.iter().any(|item| item.action == go.action));
    assert!(!block_on(run(app, &go)).dismiss);
}

#[test]
fn maps_reopen_real_local_archives_without_creating_data_or_crossing_profiles() {
    use yukon_engine::MockBrowserEngine;
    use yukon_state::persistence::session::{LoadOptions, SessionData};
    use yukon_state::{BrowserStore, IdGen};

    let _scope = ControlScope::isolated();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = Arc::new(BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("atlas"),
    ));
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            frame: None,
            url: Some("https://guide.test/".into()),
        })
        .unwrap()
        .window
        .unwrap();
    let app = AppCoordinator::new(
        store,
        Arc::new(MockBrowserEngine::started()),
        crate::CoordinatorConfig {
            data_dir: Some(root.into()),
            ..Default::default()
        },
    );
    let state = app.shown_state();
    let go = request(&app, &state.active_tab(window.as_str()).unwrap().id);
    let owner = &go.origin.profile;
    let created = state.profiles[owner].created_at;
    let key = format!("{:x}", Sha256::digest(format!("{created}/{owner}")));
    assert!(Library::read(root, &state, owner).items.is_empty());
    assert!(!root.join("Notes").exists());
    assert!(!root.join("Snapshots").exists());
    let notes = root.join("Notes");
    let copies = root.join("Snapshots").join(&key);
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::create_dir_all(&copies).unwrap();
    let revision = Uuid::new_v4();
    let id = Uuid::new_v4();
    let note = json!({"revision":revision, "site":"https://guide.test","page":null,"label":"label", "text":"A field note"});
    let book = json!({"owner":key,"notes":[note],"version":1});
    std::fs::write(notes.join(format!("{key}.json")), book.to_string()).unwrap();
    let snapshot = json!({"version":1,"at":1,"url":"https://guide.test/page","title":"A guide","page":"0".repeat(64),"text":"Only in the reader","truncated":false});
    std::fs::write(copies.join(format!("{id}.json")), snapshot.to_string()).unwrap();
    let items = block_on(run(&app, &go));
    assert!(!format!("{items:?}").contains("Only in the reader"));
    let entry = |kind| items.spatial.iter().find(|item| item.kind == kind).unwrap();
    let note = entry(SpatialKind::Note);
    assert_eq!(note.action, format!("note:edit:{revision}"));
    let edit = block_on(notes::run(
        &app,
        &window,
        owner,
        Tool::Notes,
        note.action.strip_prefix("note:").unwrap(),
        "",
    ));
    assert_eq!(edit.editor.unwrap().text, "A field note");
    let doc = entry(SpatialKind::Document);
    assert_eq!(doc.action, format!("snapshot:read:{id}:0"));
    let read = block_on(snapshots::run(
        &app,
        &window,
        owner,
        Tool::Snapshots,
        doc.action.strip_prefix("snapshot:").unwrap(),
        "",
    ));
    assert!(format!("{read:?}").contains("Only in the reader"));
    let mut reused = (*state).clone();
    Arc::make_mut(Arc::make_mut(&mut reused.profiles).get_mut(owner).unwrap()).created_at += 1;
    assert!(Library::read(root, &reused, owner).items.is_empty());
    std::fs::write(copies.join(format!("{}.json", Uuid::new_v4())), b"{").unwrap();
    let damaged = Library::read(root, &state, owner);
    assert!(damaged.partial);
    assert_eq!(damaged.items.len(), 2);
}
