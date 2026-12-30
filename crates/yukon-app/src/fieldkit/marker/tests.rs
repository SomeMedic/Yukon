use super::archive::{Anchor, access, allowed};
use super::*;
use futures::executor::block_on;
use serde_json::{Value, json};
use yukon_state::actions::PageUpdate;
use yukon_state::model::TabPage;
use yukon_state::tabs::{SecurityState, Tab};

const URL: &str = "https://example.org/river?chapter=2";

fn owner() -> Owner {
    Owner {
        profile: ProfileId::new("work"),
        created: 8,
    }
}

fn anchor(order: usize) -> Value {
    json!({"text":"Yukon", "order":order, "count":2, "left":123, "right":321, "scope":12345})
}

fn mark(order: usize, color: Color) -> Mark {
    Mark {
        id: Uuid::new_v4(),
        url: URL.to_owned(),
        color,
        anchor: serde_json::from_value(anchor(order)).unwrap(),
    }
}

#[test]
fn a_saved_occurrence_reopens_only_in_the_original_profile_and_color() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let owner = owner();
    let marked = mark(0, Color::Green);
    let id = marked.id;
    assert!(access(root, &owner, None).unwrap().marks.is_empty());
    assert!(!root.join("Highlights").exists());
    access(root, &owner, Some(Change::Save(marked))).unwrap();
    access(root, &owner, Some(Change::Save(mark(1, Color::Yellow)))).unwrap();
    let changed = access(root, &owner, Some(Change::Save(mark(0, Color::Pink)))).unwrap();
    assert_eq!(changed.marks.len(), 2);
    assert!(changed.find(id).unwrap().color == Color::Pink);
    access(root, &owner, Some(Change::Recolor(id, Color::Blue))).unwrap();
    let reopened = access(root, &owner, None).unwrap();
    assert!(reopened.find(id).unwrap().color == Color::Blue);
    assert_eq!(reopened.find(id).unwrap().url, URL);
    let other = Owner {
        profile: ProfileId::new("personal"),
        ..owner
    };
    let recreated = Owner {
        created: 9,
        ..owner.clone()
    };
    for foreign in [other, recreated] {
        assert!(access(root, &foreign, None).unwrap().marks.is_empty());
        assert!(access(root, &foreign, Some(Change::Delete(id))).is_err());
        let file = |identity: &Owner| {
            root.join("Highlights")
                .join(format!("{}.json", identity.key()))
        };
        std::fs::copy(file(&owner), file(&foreign)).unwrap();
        assert!(access(root, &foreign, None).is_err());
    }
    let private = Owner {
        profile: ProfileId::incognito(&WindowId::new("incognito"), &owner.profile),
        ..owner
    };
    assert!(access(root, &private, Some(Change::Save(mark(0, Color::Blue)))).is_err());
    access(root, &owner, Some(Change::Delete(id))).unwrap();
    let left = access(root, &owner, None).unwrap();
    assert_eq!(left.marks.len(), 1);
    assert!(left.find(id).is_none());
    assert!(left.marks[0].color == Color::Yellow);
}

#[test]
fn corruption_or_invalid_input_never_overwrites_the_library() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let owner = owner();
    access(root, &owner, Some(Change::Save(mark(0, Color::Pink)))).unwrap();
    let file = root
        .join("Highlights")
        .join(format!("{}.json", owner.key()));
    let initial = std::fs::read(&file).unwrap();
    for (field, value) in [
        ("text", json!(" ")),
        ("text", json!("\u{202e}hidden")),
        ("text", json!("🚣".repeat(513))),
        ("order", json!(2)),
        ("count", json!(2049)),
        ("count", json!(0)),
    ] {
        let mut bad = anchor(0);
        bad[field] = value;
        let selection = serde_json::from_value::<Anchor>(bad).unwrap();
        assert!(!selection.valid());
        let mut invalid = mark(1, Color::Blue);
        invalid.anchor = selection;
        assert!(access(root, &owner, Some(Change::Save(invalid))).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), initial);
    }
    for (pointer, value) in [
        ("/version", json!(2)),
        ("/marks/0/color", json!("red; } * { display:none")),
        ("/marks/0/url", json!("javascript:alert(1)")),
        ("/marks/0/anchor/count", json!(0)),
    ] {
        let mut data: Value = serde_json::from_slice(&initial).unwrap();
        *data.pointer_mut(pointer).unwrap() = value;
        let bytes = serde_json::to_vec(&data).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        assert!(access(root, &owner, Some(Change::Save(mark(0, Color::Blue)))).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
}

#[test]
fn source_guards_cover_private_stale_and_sensitive_pages() {
    for url in [
        "file:///tmp/test",
        "yukon://settings",
        "https://user:pass@example.org/",
        "https://example.org/?access_token=secret",
        "https://example.org/?%63ode=secret",
        "https://example.org/%61uth/link",
        "https://example.org/path%2Fsession/one",
        "https://example.org/?next=%2F%3Ftoken%3Dsecret",
        "https://example.org/#session",
        "https://example.org/%2574oken/secret",
        "https://example.org/?%2574oken=secret",
    ] {
        assert!(!allowed(url), "{url}");
    }
    assert!(allowed(URL));
    assert!(allowed("https://example.org/two%20words/%D1%8F"));
    let profile = ProfileId::default_profile();
    for mask in 0..256 {
        let window = WindowId::new("main");
        let mut tab = Tab::new(TabId::new("doc"), window.clone(), profile.clone(), URL, 1);
        let expected = if mask & 1 == 0 {
            profile.clone()
        } else {
            ProfileId::new("other")
        };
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
        assert_eq!(page::ready(&tab, &expected), mask == 0, "case {mask}");
    }
}

#[test]
fn tool_reads_only_an_isolated_world_then_restores_recolors_and_removes() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "marker",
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
        let tab = app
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
        tab
    };
    let source = open(Some(URL));
    let target = app.engine_tab(&source).unwrap();
    mock.set_committed_page(target, URL).unwrap();
    mock.set_page(target, URL, false).unwrap();
    let home = open(None);
    app.dispatch_action(Action::UpdatePage {
        tab: source.clone(),
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    let calls = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let seen = calls.clone();
    mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
        let expression = params["expression"].as_str().unwrap();
        let Some(arguments) = expression.strip_prefix(&format!("({})(", page::SCRIPT)) else {
            return Ok(json!({"result":{"value":null}}));
        };
        let request: Value = serde_json::from_str(arguments.strip_suffix(')').unwrap()).unwrap();
        assert_eq!(id, target);
        assert_eq!(params["contextId"], id.get() + 1000);
        assert_eq!(request["url"], URL);
        let answer = match request["marks"].as_array() {
            None => anchor(1),
            Some(marks) => json!(marks.iter().map(|mark| &mark["id"]).collect::<Vec<_>>()),
        };
        seen.lock().push(request);
        Ok(json!({"result":{"value":answer}}))
    });
    let request = |action: &str| block_on(run(&app, window, profile, Tool::Marker, action, ""));
    let first = request("");
    let save = &first.rows.last().unwrap().buttons[0].action;
    assert!(!save.contains(URL));
    mock.set_committed_page(target, "https://example.org/other")
        .unwrap();
    assert_eq!(request(save).message, changed());
    assert!(calls.lock().is_empty());
    mock.set_committed_page(target, URL).unwrap();
    let saved = request(save);
    assert_eq!(saved.rows[1].title, "Yukon");
    assert_eq!(calls.lock().last().unwrap()["marks"][0]["color"], "yellow");
    let edit = request(&saved.rows[1].buttons[1].action);
    let recolored = request(&edit.rows[0].buttons[2].action);
    assert_eq!(calls.lock().last().unwrap()["marks"][0]["color"], "blue");
    request(&recolored.rows[1].buttons[0].action);
    assert_eq!(
        app.shown_state().active_tab(window.as_str()).unwrap().id,
        source
    );
    app.pump();
    assert!(
        calls
            .lock()
            .iter()
            .any(|args| args["jump"].is_string() && args["marks"][0]["id"] == args["jump"])
    );
    app.dispatch_action(Action::ActivateTab { tab: home.clone() })
        .unwrap();
    app.dispatch_action(Action::ActivateTab { tab: source })
        .unwrap();
    calls.lock().clear();
    app.pump();
    assert_eq!(calls.lock().last().unwrap()["marks"][0]["color"], "blue");
    calls.lock().clear();
    mock.push_same_document(target, "https://example.org/river?chapter=3")
        .unwrap();
    app.pump();
    assert!(calls.lock().is_empty());
    mock.push_same_document(target, URL).unwrap();
    app.pump();
    assert_eq!(calls.lock().last().unwrap()["marks"][0]["color"], "blue");
    app.dispatch_action(Action::ActivateTab { tab: home })
        .unwrap();
    let remove = request(&recolored.rows[1].buttons[2].action);
    request(&remove.rows[0].buttons[1].action);
    assert_eq!(calls.lock().last().unwrap()["marks"], json!([]));
}
