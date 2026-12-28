use super::*;
use serde_json::json;
use yukon_state::TabId;

fn tab() -> Tab {
    let mut tab = Tab::new(
        TabId::new("source"),
        WindowId::new("window"),
        ProfileId::default_profile(),
        "https://example.test/article?token=private#secret",
        0,
    );
    tab.title = tab.url.clone();
    tab
}

fn copy() -> Snapshot {
    let tab = tab();
    let value = json!({"url":tab.url, "text":"Hello\nWorld", "truncated":false});
    from_page(&tab, &value, 1).unwrap()
}

#[test]
fn sources_exclude_other_windows_profiles_and_private_or_internal_tabs() {
    let window = WindowId::new("window");
    let profile = ProfileId::default_profile();
    for same_window in [false, true] {
        for same_profile in [false, true] {
            for private in [false, true] {
                for web in [false, true] {
                    let mut tab = tab();
                    if !same_window {
                        tab.window_id = WindowId::new("other");
                    }
                    if !same_profile {
                        tab.profile_id = ProfileId::new("other");
                    }
                    if private {
                        tab.profile_id = ProfileId::incognito(&window, &tab.profile_id);
                    }
                    if !web {
                        tab.url = "chrome://settings".to_owned();
                    }
                    assert_eq!(
                        eligible(&tab, &window, &profile),
                        same_window && same_profile && !private && web
                    );
                }
            }
        }
    }
}

#[test]
fn capture_rejects_browser_navigation_and_unbounded_payloads() {
    let mut tab = tab();
    let key = source_id(&tab);
    let mut value = json!({"url":tab.url,"text":"text","truncated":false});
    tab.url.push('x');
    assert_ne!(source_id(&tab), key);
    assert!(from_page(&tab, &value, 1).is_none());
    value["url"] = json!(tab.url);
    for invalid in ["   ".to_owned(), "x".repeat(archive::MAX_TEXT + 1)] {
        value["text"] = json!(invalid);
        assert!(from_page(&tab, &value, 1).is_none());
    }
    value["text"] = json!("text");
    tab.profile_id = ProfileId::incognito(&tab.window_id, &tab.profile_id);
    assert!(from_page(&tab, &value, 1).is_none());
}

#[test]
fn copies_remain_private_to_the_original_profile_across_restarts_and_delete_cleanly() {
    let root = tempfile::tempdir().unwrap();
    let profile = ProfileId::default_profile();
    let snapshot = copy();
    let folder = archive::open(root.path(), &profile, 0).unwrap();
    let id = archive::save(&folder, &snapshot).unwrap();
    drop(folder);
    let reopened = archive::open(root.path(), &profile, 0).unwrap();
    assert_eq!(archive::list(&reopened).unwrap(), vec![id]);
    let loaded = archive::read(&reopened, id).unwrap();
    assert_eq!(loaded.text, "Hello\nWorld");
    assert_eq!(loaded.url, "https://example.test/article");
    let bytes = serde_json::to_string(&loaded).unwrap();
    assert!(!bytes.contains("private") && !bytes.contains("secret"));
    let other = archive::open(root.path(), &ProfileId::new("../../other"), 0).unwrap();
    let recreated = archive::open(root.path(), &profile, 1).unwrap();
    for isolated in [other, recreated] {
        assert!(archive::list(&isolated).unwrap().is_empty());
        assert!(archive::read(&isolated, id).is_err());
        assert!(archive::delete(&isolated, id).is_err());
    }
    let private = ProfileId::incognito(&WindowId::new("window"), &profile);
    assert!(archive::open(root.path(), &private, 0).is_err());
    archive::delete(&reopened, id).unwrap();
    assert!(archive::list(&reopened).unwrap().is_empty());
    assert!(archive::read(&reopened, id).is_err());
}

#[test]
fn offline_reading_and_comparison_use_plain_text_and_internal_actions_only() {
    let mut saved = copy();
    let mut live = copy();
    let id = Uuid::new_v4();
    saved.text = "<script>event()</script>\n<img src='https://test.invalid'>".to_owned();
    let panel = reader::read(id, &saved, 0, "");
    assert_eq!(panel.rows[1].detail, saved.text);
    assert!(
        panel
            .rows
            .iter()
            .flat_map(|r| &r.buttons)
            .all(|b| !b.action.contains("http"))
    );
    let identical = reader::compare(id, &saved, &saved, 0);
    assert_eq!(identical.rows.len(), 1);
    live.text = "New content".to_owned();
    let changed = reader::compare(id, &saved, &live, usize::MAX);
    assert_eq!(changed.rows[1].detail, saved.text);
    assert_eq!(changed.rows[2].detail, live.text);
}

#[test]
fn malformed_and_future_documents_do_not_hide_other_snapshots() {
    let root = tempfile::tempdir().unwrap();
    let folder = archive::open(root.path(), &ProfileId::default_profile(), 0).unwrap();
    let mut snapshot = copy();
    let valid = archive::save(&folder, &snapshot).unwrap();
    snapshot.version += 1;
    assert!(archive::save(&folder, &snapshot).is_err());
    for bytes in [b"{".to_vec(), serde_json::to_vec(&snapshot).unwrap()] {
        let id = Uuid::new_v4();
        folder.replace(&format!("{id}.json"), &bytes).unwrap();
        assert!(archive::read(&folder, id).is_err());
        assert!(archive::read(&folder, valid).is_ok());
        let panel = library(&folder, 0).unwrap();
        assert!(panel.rows.iter().any(|r| r.title == snapshot.title));
        assert!(panel.rows.iter().any(|r| r.detail == id.to_string()));
    }
}

#[test]
fn capture_reads_only_an_existing_document_in_an_isolated_world() {
    use futures::FutureExt;

    let _scope = crate::control_scope::ControlScope::isolated();
    let world = crate::tab_lifecycle::tests::World::new(1);
    let state = world.app.store.snapshot();
    let tab = &state.tabs[&world.hidden[0]];
    let target = world.engine_tab(&tab.id);
    let url = tab.url.clone();
    world
        .engine
        .set_devtools_handler("Page.createIsolatedWorld", move |id, args| {
            assert_eq!(id, target);
            assert_eq!(args["worldName"], WORLD.name);
            assert_eq!(args["grantUniveralAccess"], false);
            Ok(json!({"executionContextId": 42}))
        });
    world
        .engine
        .set_devtools_handler("Runtime.evaluate", move |id, args| {
            assert_eq!(id, target);
            assert_eq!(args["contextId"], 42);
            assert_eq!(args["expression"], CAPTURE);
            Ok(json!({"result":{"value":{"url":url, "text":"Static content", "truncated":false}}}))
        });
    let snapshot = capture(&world.app, &tab.window_id, &tab.profile_id, tab)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.text, "Static content");
    let mut private = tab.as_ref().clone();
    private.live.ghost_url = Some(private.url.clone());
    assert!(!eligible(&private, &private.window_id, &private.profile_id));
}
