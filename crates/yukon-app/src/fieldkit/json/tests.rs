use super::*;

#[test]
fn string_keys_indices_numbers_and_control_codes_have_stable_paths() {
    let input = r#"{"z": [42, {"a.b": {"0": [{"\"\\\n\u202e": -4.00E+205}]}}], "":false, "a":1234567890123456789012345678901234567890}"#;
    let nodes = tree::parse(input).unwrap();
    assert_eq!(nodes.len(), 10);
    assert_eq!(tree::path(&nodes, 0), "$");
    assert_eq!(tree::path(&nodes, 2), r#"$["z"][0]"#);
    assert_eq!(
        tree::path(&nodes, 7),
        r#"$["z"][1]["a.b"]["0"][0]["\"\\\n\u202e"]"#
    );
    assert_eq!(nodes[7].summary(), "-4.00E+205");
    assert_eq!(tree::path(&nodes, 8), r#"$[""]"#);
    assert_eq!(
        nodes[9].summary(),
        "1234567890123456789012345678901234567890"
    );
    assert_eq!(nodes[1].end, 8);
    assert_eq!(nodes[7].depth, 6);
    assert_eq!(nodes[0].summary(), "{ 3 }");
    assert_eq!(nodes[1].summary(), "[ 2 ]");
    assert_eq!(tree::excerpt("Юкон🚣", 4), "Юкон…");
}

#[test]
fn reject_invalid_syntax_collisions_and_trailing_text() {
    for input in [
        "",
        "false true",
        "[1 2]",
        "[3,]",
        "01",
        "1.0x",
        "1e+",
        "true\\n",
        "{",
        "\u{a0}0",
        "{1:true}",
        "{null:1}",
        r#"{"id":1,"\u0069d":2}"#,
        r#""\ud800""#,
        r#"{"x",true}"#,
        "[}",
        "[0]{}",
        "{\"a\":1,}",
    ] {
        assert!(tree::parse(input).is_err(), "{input:?}");
    }
    for text in [
        "false",
        "null",
        "[]",
        "{}",
        "-0.00e-2",
        "\"a\\t🍁\"",
        "\u{feff} { \"a\":2, \"b\": [1, false] } \n",
    ] {
        assert!(tree::parse(text).is_ok(), "{text:?}");
    }
}

#[test]
fn bounded_input_size_width_and_depth() {
    let bytes = format!("\"{}\"", "x".repeat(tree::MAX_BYTES - 2));
    assert!(tree::parse(&bytes).is_ok());
    assert_eq!(tree::parse(&(bytes + " ")).err(), Some(tree::large()));
    let list = |n| format!("[{}0]", "0,".repeat(n));
    assert_eq!(tree::parse(&list(16_382)).unwrap().len(), 16_384);
    assert_eq!(tree::parse(&list(16_383)).err(), Some(tree::large()));
    let nested = |n| format!("{}0{}", "[".repeat(n), "]".repeat(n));
    assert!(tree::parse(&nested(79)).is_ok());
    assert_eq!(tree::parse(&nested(80)).err(), Some(tree::large()));
}

#[test]
fn search_inside_collapsed_branches_reveals_ancestors_and_pages() {
    let values = (0..35)
        .map(|id| format!(r#"{{"город":"Юкон {id}"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let mut viewer = Viewer::new(&format!("[{values}]"), "test").unwrap();
    assert!(viewer.change("copy", Some(2), "").is_err());
    assert!(viewer.change("copy", Some(68), "").is_err());
    assert!(viewer.change("page", Some(usize::MAX), "").is_err());
    viewer.change("search", None, "юКоН").unwrap();
    let panel = viewer.panel("id", false);
    assert_eq!(panel.rows[0].detail, "35");
    viewer.change("page", Some(2), "").unwrap();
    assert_eq!(
        viewer.change("copy", Some(68), "").unwrap().unwrap(),
        r#"$[33]["город"]"#
    );
    viewer.change("show", Some(68), "").unwrap();
    let panel = viewer.panel("id", false);
    assert!(
        panel
            .rows
            .iter()
            .any(|r| r.title == "→ \"город\"" && r.detail == "\"Юкон 33\"" && r.depth == 2)
    );
    assert_eq!(panel.prompt.unwrap().value, "");
    viewer.change("search", None, "ГОРОД").unwrap();
    assert_eq!(viewer.panel("id", false).rows[0].detail, "35");
    viewer.change("search", None, "невозможно").unwrap();
    assert_eq!(viewer.panel("id", false).rows[0].detail, "0");
    viewer.change("reset", None, "").unwrap();
    assert_eq!(viewer.panel("id", false).rows[1].title, "1 / 4");
}

#[test]
fn all_combinations_of_folded_ancestors_hide_descendants_and_actions() {
    let text = r#"{"site":{"list":[{"key":"leaf"}]},"tail":true}"#;
    for mask in 0..16 {
        let mut viewer = Viewer::new(text, "test").unwrap();
        for id in 1..4 {
            viewer.change("toggle", Some(id), "").unwrap();
        }
        for id in (0..4).rev() {
            if mask & (1 << id) == 0 {
                viewer.change("toggle", Some(id), "").unwrap();
            }
        }
        let visible = viewer.panel("opaque", false);
        for id in 0..6 {
            let required = if id == 5 { 1 } else { (1 << id) - 1 };
            let shown = mask & required == required;
            let action = format!("copy:opaque:{id}");
            assert_eq!(
                visible
                    .rows
                    .iter()
                    .flat_map(|r| &r.buttons)
                    .any(|b| b.action == action),
                shown
            );
            assert_eq!(viewer.change("copy", Some(id), "").is_ok(), shown);
        }
        viewer.change("search", None, "leaf").unwrap();
        assert_eq!(
            viewer.change("copy", Some(4), "").unwrap().unwrap(),
            r#"$["site"]["list"][0]["key"]"#
        );
    }
}

#[test]
fn long_paths_show_the_matching_leaf_and_copy_the_full_key() {
    let name = "Клуэйн🚣".repeat(12_000);
    let doc = format!(r#"{{"{name}": {{"a.b": {{"spot":"river"}}}}}}"#);
    let mut viewer = Viewer::new(&doc, "test").unwrap();
    viewer.change("search", None, "river").unwrap();
    let panel = viewer.panel("once", false);
    let title = &panel.rows[1].title;
    assert!(title.ends_with(r#"["a.b"]["spot"]"#));
    assert!(title.chars().count() <= 120);
    assert_eq!(
        viewer.change("copy", Some(3), "").unwrap().unwrap(),
        format!(r#"$["{name}"]["a.b"]["spot"]"#)
    );
}

#[test]
fn short_sequences_agree_with_the_json_grammar() {
    fn verify(text: &mut String) {
        assert_eq!(
            tree::parse(text).is_ok(),
            serde_json::from_str::<serde_json::Value>(text).is_ok(),
            "{text:?}"
        );
        if text.len() < 4 {
            for c in r#"[]{}"\01:,-.e "#.chars() {
                text.push(c);
                verify(text);
                text.pop();
            }
        }
    }
    verify(&mut String::new());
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
fn json_uses_the_active_document_or_a_selected_tab_and_rechecks_before_copy() {
    use futures::executor::block_on;
    use serde_json::json;
    use yukon_state::actions::PageUpdate;
    use yukon_state::{Action, NewTab};

    const URL: &str = "https://example.org/river.json?chapter=private";
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "json",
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
    let tab = open(Some(URL));
    let target = app.engine_tab(&tab).unwrap();
    mock.set_committed_page(target, URL).unwrap();
    mock.set_page(target, URL, false).unwrap();
    app.dispatch_action(Action::UpdatePage {
        tab,
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
        let expression = params["expression"].as_str().unwrap();
        if !expression.starts_with(&format!("({})(", source::SCRIPT)) {
            return Ok(json!({"result":{"value":null}}));
        }
        assert_eq!(id, target);
        assert_eq!(params["contextId"], id.get() + 1000);
        assert!(expression.ends_with(&format!("({},{})", json!(URL), tree::MAX_BYTES)));
        Ok(json!({"result":{"value":r#"{"a.b":[123]}"#}}))
    });
    let invoke =
        |action: &str, input: &str| block_on(run(&app, window, profile, Tool::Json, action, input));
    let page = invoke("", "");
    assert_eq!(page.rows[0].title, t("JSON nodes"));
    assert_eq!(page.rows[0].detail, "3");
    assert_eq!(page.rows[2].title, r#""a.b""#);
    assert!(!page.message.contains("private"));
    let expanded = invoke(&page.rows[2].buttons[0].action, "");
    assert_eq!(expanded.rows[3].detail, "123");
    assert!(copies(&app).is_empty());
    let copy = &expanded.rows[3].buttons[0].action;
    assert!(!copy.contains("a.b"));
    let copied = invoke(copy, "");
    assert_eq!(copies(&app), [r#"$["a.b"][0]"#]);
    assert_eq!(invoke(copy, "").message, changed());
    assert!(copies(&app).is_empty());

    open(None);
    assert_eq!(
        invoke(&copied.rows[3].buttons[0].action, "").message,
        changed()
    );
    let list = invoke("", "");
    let item = list.rows.iter().find(|r| r.title == "example.org").unwrap();
    assert_eq!(item.detail, "/river.json");
    let candidate = &item.buttons[0].action;
    assert!(!candidate.contains("private"));
    let document = invoke(candidate, "");
    let path = &document.rows[2].buttons[1].action;
    mock.set_committed_page(target, "https://example.org/other")
        .unwrap();
    assert_eq!(invoke(path, "").message, changed());
    assert_eq!(invoke(candidate, "").message, changed());
    assert!(copies(&app).is_empty());
    assert_eq!(invoke("paste", "").prompt.unwrap().value, "");
    assert_eq!(invoke("parse", "{bad").prompt.unwrap().value, "{bad");
    assert!(app.fieldkit.json.lock().slots.is_empty());
    assert_eq!(
        block_on(run(
            &app,
            window,
            &ProfileId::incognito(window, profile),
            Tool::Json,
            "parse",
            "true"
        ))
        .message,
        changed(),
    );
    let pasted = invoke("parse", r#"{"Клуэйн":true}"#);
    let search = &pasted.prompt.unwrap().submit;
    let found = invoke(search, "TRUE");
    assert_eq!(found.rows[1].title, r#"$["Клуэйн"]"#);
    let path = &found.rows[1].buttons[1].action;
    clear(&mut app.fieldkit.json.lock(), |p| p == profile);
    assert_eq!(invoke(path, "").message, changed());
    assert!(copies(&app).is_empty());
}

fn slot(i: usize) -> Slot {
    Slot {
        origin: Origin {
            profile: ProfileId::default_profile(),
            window: WindowId::new(format!("window-{i}")),
            tab: TabId::new("one"),
        },
        navigation: 1,
        id: Uuid::new_v4(),
        token: Uuid::new_v4(),
        source: None,
        viewer: Some(Viewer::new("42", "test").unwrap()),
    }
}

#[test]
fn sessions_are_bounded_and_an_old_timer_cannot_purge_a_replacement() {
    let mut state = State::default();
    for i in 0..=MAX_WINDOWS {
        state.start(slot(i));
    }
    assert_eq!(state.slots.len(), MAX_WINDOWS);
    assert!(
        state
            .slots
            .iter()
            .all(|s| s.origin.window.as_str() != "window-0")
    );
    let old = state.slots[0].id;
    state.start(slot(MAX_WINDOWS));
    state.expire(old);
    assert_eq!(state.slots.len(), MAX_WINDOWS);
    state.expire(state.slots[0].id);
    assert_eq!(state.slots.len(), MAX_WINDOWS - 1);
    clear(&mut state, |p| p != &ProfileId::default_profile());
    assert_eq!(state.slots.len(), MAX_WINDOWS - 1);
    clear(&mut state, |_| true);
    assert!(state.slots.is_empty());
}

#[gpui::test]
fn the_view_expires_without_any_more_actions(cx: &mut gpui::TestAppContext) {
    let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, _) = crate::coordinator::tests::plain_app();
    assert!(app.background_executor.set(cx.executor()).is_ok());
    let session = slot(0);
    let id = session.id;
    app.fieldkit.json.lock().start(session);
    schedule(&app, id);
    cx.run_until_parked();
    cx.executor().advance_clock(RETENTION / 2);
    cx.run_until_parked();
    app.poll_parked();
    assert_eq!(app.fieldkit.json.lock().slots.len(), 1);
    cx.executor().advance_clock(RETENTION);
    cx.run_until_parked();
    app.poll_parked();
    assert!(app.fieldkit.json.lock().slots.is_empty());
}
