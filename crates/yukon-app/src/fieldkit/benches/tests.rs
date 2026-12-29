use super::*;
use serde_json::json;
use yukon_state::model::{Frame, Orientation, TabLayout};
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, BrowserStore, IdGen, NewTab, TabId};

fn store() -> BrowserStore {
    BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 100),
        IdGen::with_launch("benches"),
    )
}

fn open(store: &BrowserStore, url: &str) -> WindowId {
    store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(ProfileId::default_profile()),
            frame: Some(Frame::new(-1600.0, 44.0, 1180.0, 800.0)),
            url: Some(url.into()),
        })
        .unwrap()
        .window
        .unwrap()
}

fn add(store: &BrowserStore, window: &WindowId, url: Option<&str>) -> TabId {
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: url.map(str::to_string),
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap()
}

fn coordinator(store: &BrowserStore) -> std::sync::Arc<AppCoordinator> {
    use std::sync::Arc;
    AppCoordinator::new(
        Arc::new(BrowserStore::in_memory(
            (*store.snapshot()).clone(),
            IdGen::with_launch("preview"),
        )),
        Arc::new(yukon_engine::MockBrowserEngine::started()),
        crate::CoordinatorConfig::default(),
    )
}

fn capture(store: &BrowserStore) -> Workbench {
    Workbench::capture(
        &coordinator(store),
        &ProfileId::default_profile(),
        "  Дизайн  ",
        1_786_000_000_000,
    )
    .unwrap()
}

fn owner() -> String {
    archive::key(&ProfileId::default_profile(), 0).unwrap()
}

#[test]
fn a_reopened_workbench_restores_geometry_group_split_focus_and_tab_order_without_history() {
    let source = store();
    let first = open(&source, "https://books.example/1");
    let a = source
        .snapshot()
        .active_tab(first.as_str())
        .unwrap()
        .id
        .clone();
    let b = add(&source, &first, Some("https://books.example/2"));
    source
        .dispatch(Action::SetTabLayout {
            window: Some(first.clone()),
            layout: TabLayout::Top,
        })
        .unwrap();
    source
        .dispatch(Action::SetMuted {
            tab: a.clone(),
            muted: true,
        })
        .unwrap();
    source
        .dispatch(Action::GroupTabs {
            tabs: vec![a.clone(), b.clone()],
            name: "Reading".into(),
            pinned: false,
        })
        .unwrap();
    source
        .dispatch(Action::SplitTabs {
            tabs: vec![a.clone(), b.clone()],
            orientation: Orientation::Vertical,
        })
        .unwrap();
    let split = source.snapshot().split_of(a.as_str()).unwrap().id.clone();
    source
        .dispatch(Action::ResizeSplit {
            split,
            sizes: vec![0.35, 0.65],
        })
        .unwrap();
    let second = open(&source, "https://notes.example/");
    let max = Frame::new(0.0, 22.0, 1920.0, 1058.0);
    source
        .dispatch(Action::SetWindowFrame {
            window: second,
            frame: Some(max),
            maximized: true,
            fitted: false,
        })
        .unwrap();
    source
        .dispatch(Action::FocusWindow {
            window: first.clone(),
        })
        .unwrap();
    source
        .dispatch_at(Action::ActivateTab { tab: b }, 2_000_000_000_000)
        .unwrap();
    add(&source, &first, None);
    let saved = capture(&source);
    assert_eq!(saved.name, "Дизайн");
    assert_eq!(saved.windows.len(), 2);
    assert_eq!(saved.tab_count(), 3);
    let root = tempfile::tempdir().unwrap();
    let owner = owner();
    let folder = archive::open(root.path(), &owner).unwrap();
    let id = archive::save(&folder, &owner, &saved).unwrap();
    drop(folder);
    drop(source);
    let folder = archive::open(root.path(), &owner).unwrap();
    let bench = archive::read(&folder, &owner, id).unwrap();
    let target = store();
    let origin = open(&target, "https://draft.example/");
    let active = add(&target, &origin, None);
    let before = target.snapshot();
    let revision = target.current().0;
    bench
        .restore(&target, &origin, &active, &ProfileId::default_profile())
        .unwrap();
    let after = target.snapshot();
    assert_eq!(target.current().0, revision + 1);
    assert_eq!(
        before.windows[&origin].tab_ids,
        after.windows[&origin].tab_ids
    );
    let copies: Vec<_> = after
        .window_order
        .iter()
        .filter(|id| !before.windows.contains_key(*id))
        .map(|id| &after.windows[id])
        .collect();
    assert_eq!(copies.len(), 2);
    let pair = copies[0];
    assert_eq!(after.focus_order.first(), Some(&pair.id));
    assert_eq!(pair.frame, Some(Frame::new(-1600.0, 44.0, 1180.0, 800.0)));
    assert_eq!(pair.tab_layout, Some(TabLayout::Top));
    let urls: Vec<_> = pair
        .tab_ids
        .iter()
        .map(|id| after.tabs[id].url.as_str())
        .collect();
    assert_eq!(urls, ["https://books.example/1", "https://books.example/2"]);
    assert!(after.tabs[&pair.tab_ids[0]].muted);
    assert_eq!(
        after.active_tab(pair.id.as_str()).unwrap().url,
        "https://books.example/2"
    );
    assert_eq!(
        after.group_of(pair.tab_ids[0].as_str()).unwrap().name,
        "Reading"
    );
    let split = after.split_of(pair.tab_ids[0].as_str()).unwrap();
    assert_eq!(split.orientation, Orientation::Vertical);
    assert_eq!(
        split.slots.iter().map(|s| s.size()).collect::<Vec<_>>(),
        [0.35, 0.65]
    );
    assert_eq!(copies[1].frame, Some(max));
    assert!(copies[1].maximized);
    assert_eq!(copies[1].tab_ids.len(), 1);
    archive::delete(&folder, id).unwrap();
    assert!(archive::list(&folder).unwrap().is_empty());
    assert_eq!(after.windows.len(), target.snapshot().windows.len());
}

#[test]
fn saved_layouts_exclude_private_other_profile_internal_and_sensitive_links() {
    let store = store();
    let first = open(&store, "https://public.example/");
    for url in [
        "https://id.example/?access_token=secret",
        "https://user:pw@id.example/",
        "https://id.example/#secret",
        "yukon://history",
    ] {
        add(&store, &first, Some(url));
    }
    let other = store
        .dispatch(Action::CreateProfile {
            name: "Other".into(),
            color: None,
            icon: None,
        })
        .unwrap()
        .profile
        .unwrap();
    for (kind, profile) in [
        (WindowKind::Incognito, None),
        (WindowKind::Main, Some(other)),
    ] {
        store
            .dispatch(Action::OpenWindow {
                kind,
                profile,
                frame: None,
                url: Some("https://hidden.example/".into()),
            })
            .unwrap();
    }
    let bench = capture(&store);
    assert_eq!(bench.tab_count(), 1);
    let raw = serde_json::to_string(&bench).unwrap();
    for secret in [
        "access_token",
        "hidden.example",
        "id.example",
        "yukon://history",
    ] {
        assert!(!raw.contains(secret));
    }
    let root = tempfile::tempdir().unwrap();
    let folder = archive::open(root.path(), &owner()).unwrap();
    let id = archive::save(&folder, &owner(), &bench).unwrap();
    for other in [
        archive::key(&ProfileId::new("../../other"), 0).unwrap(),
        archive::key(&ProfileId::default_profile(), 1).unwrap(),
    ] {
        assert!(archive::read(&folder, &other, id).is_err());
        let isolated = archive::open(root.path(), &other).unwrap();
        assert!(archive::list(&isolated).unwrap().is_empty());
        assert!(archive::delete(&isolated, id).is_err());
    }
    assert!(
        archive::key(
            &ProfileId::incognito(&first, &ProfileId::default_profile()),
            0
        )
        .is_err()
    );
    assert!(archive::open(root.path(), "../../other").is_err());
}

#[test]
fn damaged_documents_cannot_inject_profiles_actions_or_privileged_pages() {
    let store = store();
    open(&store, "https://first.example/");
    let bench = capture(&store);
    let root = tempfile::tempdir().unwrap();
    let folder = archive::open(root.path(), &owner()).unwrap();
    let id = archive::save(&folder, &owner(), &bench).unwrap();
    let damaged = Uuid::new_v4();
    for (path, bad) in [
        ("/version", json!(2)),
        ("/focused", json!(100)),
        ("/owner", json!("different")),
        ("/windows/0/frame", json!([0, 0, -1, 20])),
        ("/windows/0/layout/tabs/0/url", json!("javascript:alert(1)")),
        (
            "/windows/0/layout/tabs/0/url",
            json!("https://example.org/?token=secret"),
        ),
        ("/windows/0/layout/tabs/0/profile", json!("other")),
        ("/windows/0/layout/tabs/0/active", json!(false)),
        ("/windows/0/layout/tabs/0/pinKind", json!("tile")),
        ("/windows/0/layout/tabs/0/groupId", json!("missing")),
        (
            "/windows/0/layout/splits",
            json!([{"orientation":"horizontal","slots":[{"tabId":"0","size":0.5},{"tabId":"0","size":0.5}]}]),
        ),
    ] {
        let mut raw = serde_json::to_value(&bench).unwrap();
        *raw.pointer_mut(path).unwrap() = bad;
        folder
            .replace(
                &format!("{damaged}.json"),
                &serde_json::to_vec(&raw).unwrap(),
            )
            .unwrap();
        assert!(archive::read(&folder, &owner(), damaged).is_err(), "{path}");
        assert!(archive::read(&folder, &owner(), id).is_ok());
    }
    let panel = library(&folder, &owner(), "").unwrap();
    assert_eq!(panel.rows.len(), 2);
    let damaged_row = panel
        .rows
        .iter()
        .find(|r| r.detail == damaged.to_string())
        .unwrap();
    assert_eq!(damaged_row.buttons.len(), 1);
    assert_eq!(damaged_row.buttons[0].action, format!("remove:{damaged}"));
}

#[test]
fn a_stale_origin_or_removed_container_cannot_partially_restore_windows() {
    let store = store();
    let w = open(&store, "https://first.example/");
    open(&store, "https://second.example/");
    let stale = add(&store, &w, None);
    let active = add(&store, &w, None);
    let before = store.snapshot();
    let profile = ProfileId::default_profile();
    assert!(
        capture(&store)
            .restore(&store, &w, &stale, &profile)
            .is_err()
    );
    let mut bench = capture(&store);
    bench.windows[1].layout.tabs[0].container = Some(yukon_state::ContainerId::new("gone"));
    assert!(bench.restore(&store, &w, &active, &profile).is_err());
    assert!(Arc::ptr_eq(&before, &store.snapshot()));
}

#[test]
fn names_are_bounded_and_never_become_a_path() {
    let store = store();
    let profile = ProfileId::default_profile();
    assert!(Workbench::capture(&coordinator(&store), &profile, "Test", 1).is_err());
    open(&store, "https://first.example/");
    for name in ["", "  ", "Name\nName", &"x".repeat(81)] {
        assert!(Workbench::capture(&coordinator(&store), &profile, name, 1).is_err());
    }
    let bench = Workbench::capture(&coordinator(&store), &profile, "../../name", 1).unwrap();
    let root = tempfile::tempdir().unwrap();
    let folder = archive::open(root.path(), &owner()).unwrap();
    let id = archive::save(&folder, &owner(), &bench).unwrap();
    assert_eq!(folder.names().unwrap(), [format!("{id}.json")]);
    assert_eq!(
        archive::read(&folder, &owner(), id).unwrap().name,
        "../../name"
    );
}

#[test]
fn long_group_names_stay_valid_utf8_after_saving() {
    let source = store();
    let window = open(&source, "https://a.example/");
    let a = source
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    let b = add(&source, &window, Some("https://b.example/"));
    source
        .dispatch(Action::GroupTabs {
            tabs: vec![a, b],
            name: "天".repeat(128),
            pinned: false,
        })
        .unwrap();
    let bench = capture(&source);
    let bytes = serde_json::to_vec(&bench).unwrap();
    let copy: Workbench = serde_json::from_slice(&bytes).unwrap();
    let name = &copy.windows[0].layout.groups[0].name;
    assert!(!name.is_empty() && name.len() <= 256);
    assert!(name.chars().all(|c| c == '天'));
}

#[test]
fn a_stacked_third_pane_keeps_both_ratios_and_rejects_invalid_proportions() {
    use yukon_state::saved_layout::{LayoutSlot, LayoutSplit};
    let source = store();
    let window = open(&source, "https://a.example/");
    add(&source, &window, Some("https://b.example/"));
    add(&source, &window, Some("https://c.example/"));
    let mut bench = capture(&source);
    bench.windows[0].layout.splits.push(LayoutSplit {
        id: None,
        orientation: Orientation::Horizontal,
        slots: vec![
            LayoutSlot::Pane { size: 0.4, tab: 0 },
            LayoutSlot::Stack {
                size: 0.6,
                stack: [1, 2],
                stack_sizes: [0.3, 0.7],
            },
        ],
    });
    let mut raw = serde_json::to_value(&bench).unwrap();
    let copy: Workbench = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(
        copy.windows[0].layout.splits,
        bench.windows[0].layout.splits
    );
    for pair in [
        json!([0.0, 1.0]),
        json!([0.5, 0.8]),
        json!([1.2, -0.2]),
        json!([0.2]),
    ] {
        raw["windows"][0]["layout"]["splits"][0]["slots"][1]["stackSizes"] = pair;
        assert!(serde_json::from_value::<Workbench>(raw.clone()).is_err());
    }
}

#[test]
fn private_launch_does_not_save_the_regular_windows_held_for_later() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let store = store();
    let window = open(&store, "https://held.example/");
    let app = coordinator(&store);
    app.held_windows.lock().insert(window);
    assert!(Workbench::capture(&app, &ProfileId::default_profile(), "Held", 1).is_err());
}
