use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use futures::executor::block_on;
use parking_lot::Mutex;
use serde_json::{Value, json};
use yukon_engine::EngineEvent;
use yukon_state::actions::PageUpdate;
use yukon_state::{Action, NewTab};

use super::super::assets;
use super::*;

const SITE: &str = "https://example.org";
const URL: &str = "https://example.org/trail?token=unlisted#private";

fn report(rows: Vec<Value>, assets: bool) -> Option<Snapshot> {
    Snapshot::from_page(
        json!({ "rows": rows, "truncated": false, "load": 321 }),
        assets,
        None,
        SITE,
    )
}

fn page() -> Page {
    Page {
        tab: TabId::new("tab"),
        engine: EngineTabId::from_raw(1).unwrap(),
        site: SITE.into(),
        path: "/".into(),
        token: 42,
    }
}

#[test]
fn rejects_malformed_untrusted_page_payloads_and_hides_sensitive_paths() {
    for path in [
        "file:///Users/other",
        "data:image/svg+xml,<svg/>",
        "javascript:void(0)",
        "https://u:p@example.org/1",
        "https://example.org/api?token=secret",
        "https://example.org/api#private",
        "https://example.org/\nnot",
        "https://example.org/../private",
        "http://example.org\\path",
    ] {
        assert!(report(vec![json!({"kind":"document","path":path})], false).is_none());
    }
    for path in [
        "%74oken/123",
        "api_key/hidden",
        "oauth/foo",
        "public%3Ftoken%3Dsecret",
        "%2fsecret",
        "callback/xyz",
        "download/ghp_private",
        "foo/%E2%80%AEfake",
    ] {
        let path = format!("{SITE}/{path}");
        let snapshot = report(
            vec![json!({"kind":"fetch","path":path, "status":401})],
            false,
        )
        .unwrap();
        let entry = &snapshot.rows[0];
        assert_eq!(entry.address(), None);
        assert!(entry.error());
        assert_eq!(entry.title(), t("Private path"));
    }
    let item = json!({"kind":"fetch","path":"https://example.org/api"});
    for (field, value) in [
        ("status", json!(600)),
        ("bytes", json!(-1)),
        ("start", json!(86400001)),
        ("name", json!("Bob")),
        ("cookies", json!("ignored")),
        ("kind", json!("custom")),
    ] {
        let mut bad = item.clone();
        bad[field] = value;
        assert!(report(vec![bad], false).is_none());
    }
    assert!(report(vec![item; 501], false).is_none());
    assert!(report(vec![json!({"kind":"font","name":"Secret"})], false).is_none());
    for label in [
        "not\u{2028}text",
        "act\u{202e}exe",
        "key=private",
        "api_key",
        "%74oken",
        "https://example.org",
    ] {
        let hidden = report(vec![json!({"kind":"font","name":label})], true).unwrap();
        assert_eq!(hidden.rows[0].title(), t("Font"));
        assert!(hidden.rows[0].address().is_none());
    }
}

#[test]
fn filters_keep_unknown_status_out_of_errors_and_preserve_page_offsets() {
    let source = page();
    let keys = RandomState::new();
    let sample = report(
        (0..19)
            .map(|i| {
                json!({
                    "kind": if i == 2 { "xhr" } else { "script" },
                    "path": format!("{SITE}/trail-{i}.js"),
                    "status": match i { 1 => Some(404), 2 => Some(503), 3 => None, _ => Some(200) },
                    "duration": if i == 8 { 1000 } else { 999 },
                })
            })
            .collect(),
        false,
    )
    .unwrap();
    let render = |action, input| {
        List::parse(action, false)
            .unwrap()
            .render(&sample, &source, false, input, &keys)
    };
    let count = |panel: &Panel| {
        panel
            .rows
            .iter()
            .filter(|row| row.buttons.iter().any(|b| b.action.starts_with("detail:")))
            .count()
    };
    let first = render("list:42:all:0", "");
    assert_eq!(count(&first), PAGE);
    assert_eq!(count(&render("list:42:all:2", "")), 3);
    assert_eq!(count(&render("list:42:all:3", "")), 3);
    assert_eq!(count(&render("list:42:all:0", "tRaIl-18")), 1);
    assert_eq!(count(&render("list:42:all:0", "503")), 1);
    assert_eq!(count(&render("list:42:errors:0", "")), 2);
    assert_eq!(count(&render("list:42:errors:0", "not present")), 0);
    assert_eq!(count(&render("list:42:api:0", "")), 1);
    assert_eq!(count(&render("list:42:slow:0", "")), 1);
    assert_eq!(first.rows[5].title, "— · trail-3.js");
    assert!(!first.rows[5].parked);
    assert_eq!(
        first.rows.last().unwrap().buttons[0].action,
        "list:42:all:1"
    );
    assert_eq!(first.prompt.unwrap().submit, "list:42:all:0");
    for action in [
        "list:1:image:0",
        "list:1:other:0",
        "list:1:api:-1",
        "list:1:api:63",
        "list:1:all:0:1",
        "detail:1:all:0:500:1",
        "copy:1:all:0:0:1:0",
        "list::all:0",
    ] {
        assert!(List::parse(action, false).is_none(), "{action}");
    }
}

#[test]
fn assets_keep_groups_distinct_and_preview_only_bounded_local_pixels() {
    let image = json!({"kind":"image","path":"https://example.org/coast.webp","w":24,"h":10,"viewable":true});
    let sample = report(
        vec![
            image.clone(),
            json!({"kind":"svg","name":"SVG 1","w":90,"h":18}),
            json!({"kind":"font","name":"Summit","style":"600 · normal","loaded":true}),
            json!({"kind":"script","path":"https://cdn.example.org/module.js"}),
        ],
        true,
    )
    .unwrap();
    for (i, key) in ["image", "svg", "font", "other"].into_iter().enumerate() {
        let group = List::parse(&format!("list:42:{key}:0"), true).unwrap();
        let panel = group.render(&sample, &page(), true, "", &RandomState::new());
        assert_eq!(panel.rows.len(), 3);
        assert_eq!(panel.rows[2].title, sample.rows[i].title());
    }
    assert!(List::parse("list:1:api:0", true).is_none());
    assert_eq!(sample.rows[1].title(), "SVG 1");
    assert!(sample.rows[2].matches("summit"));
    let preview = |w: u32, h: u32, data: &str| {
        let picture = model::Picture {
            w,
            h,
            rgba: data.into(),
        };
        assets::preview(&sample.rows[0], &picture)
    };
    assert_eq!(&*preview(1, 1, "AQID/w==").unwrap().bgra, &[3, 2, 1, 255]);
    assert!(preview(0, 1, "").is_none());
    assert!(preview(1, 321, "").is_none());
    assert!(preview(1, 1, "AQID").is_none());
    assert!(preview(1, 1, "????????").is_none());
    let mut cross = image.clone();
    cross["path"] = json!("https://other.example.org/coast.webp");
    assert!(report(vec![cross], true).is_none());
    assert!(report(vec![image], false).is_none());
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
fn tools_read_the_current_document_in_isolation_and_recheck_before_copying() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "requests",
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
                    ..Default::default()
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
            title: Some("Secret title".into()),
            ..Default::default()
        },
    })
    .unwrap();
    app.pump();
    let address = "https://example.org/coast.webp";
    let path = Arc::new(Mutex::new(address));
    let requested = path.clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let newer = Arc::new(AtomicBool::new(false));
    let extra = newer.clone();
    mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
        let script = params["expression"].as_str().unwrap();
        if !script.starts_with(&format!("({SCRIPT})(")) {
            return Ok(json!({"result":{"value":null}}));
        }
        assert_eq!(id, target);
        assert_eq!(params["contextId"], id.get() + 1000);
        assert!(!script.contains("unlisted"));
        seen.fetch_add(1, Ordering::SeqCst);
        let mut rows = vec![json!({
            "kind":"image", "path":*requested.lock(), "status":200, "duration":100,
        })];
        if extra.load(Ordering::SeqCst) {
            rows.insert(0, json!({"kind":"xhr","path":"https://example.org/latest"}));
        }
        Ok(json!({"result":{"value":{"rows":rows,"truncated":false}}}))
    });
    let visit = |tool, action: &str| block_on(run(&app, window, profile, tool, action, ""));
    let network = |a: &str| visit(Tool::Requests, a);
    let gallery = |a: &str| visit(Tool::Assets, a);
    let first = network("");
    assert!(first.rows[2].title.contains("coast.webp"));
    let inspect = &first.rows[2].buttons[0].action;
    assert!(!inspect.contains("coast.webp"));
    assert_eq!(gallery(inspect).message, stale());
    let details = network(inspect);
    let action = &details.rows[0].buttons[1].action;
    assert!(copies(&app).is_empty());
    newer.store(true, Ordering::SeqCst);
    assert!(
        network(action)
            .message
            .contains(t("Copied the address without parameters or fragment."))
    );
    assert_eq!(copies(&app), [address]);
    *path.lock() = "https://example.org/new";
    assert_eq!(network(action).message, stale());
    assert!(copies(&app).is_empty());
    *path.lock() = address;
    newer.store(false, Ordering::SeqCst);
    clear(&mut app.fieldkit.requests.lock(), |_| true);
    assert_eq!(network(action).message, stale());
    assert!(copies(&app).is_empty());
    let before = calls.load(Ordering::SeqCst);
    open(None);
    let list = gallery("");
    assert_eq!(list.rows[1].title, SITE);
    assert_eq!(list.rows[1].detail, "/trail");
    assert_eq!(calls.load(Ordering::SeqCst), before);
    let select = &list.rows[1].buttons[0].action;
    assert_eq!(gallery(select).rows[2].title, "coast.webp");
    let before = calls.load(Ordering::SeqCst);
    for loading in [true, false] {
        mock.emit(EngineEvent::LoadingChanged {
            tab: target,
            loading,
        });
    }
    app.pump();
    assert_eq!(gallery(select).message, stale());
    assert_eq!(calls.load(Ordering::SeqCst), before);
    assert!(copies(&app).is_empty());
}
