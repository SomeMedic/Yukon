use serde_json::json;
use yukon_state::actions::PageUpdate;
use yukon_state::model::TabPage;
use yukon_state::{Action, NewTab};

use super::*;

const URL: &str = "https://river.test/news?token=private";

fn counts() -> serde_json::Value {
    json!({
        "tabs": 1, "paused": 0, "total": 128, "blocked": 32, "third": 48,
        "thirdBlocked": 28, "trackers": 18, "ads": 11
    })
}

#[test]
fn report_accepts_only_consistent_anonymous_counts() {
    assert!(Counts::parse(counts(), 1).is_some());
    assert!(Counts::parse(counts(), 0).is_none());
    for (field, invalid) in [
        ("tabs", json!(0)),
        ("tabs", json!(2)),
        ("paused", json!(2)),
        ("total", json!(1u64 << 53)),
        ("total", json!(31)),
        ("blocked", json!(-1)),
        ("third", json!(128)),
        ("thirdBlocked", json!(33)),
        ("thirdBlocked", json!(3.5)),
        ("ads", json!(33)),
        ("trackers", json!(33)),
        ("hostname", json!("river.test")),
        ("url", json!(URL)),
    ] {
        let mut v = counts();
        v[field] = invalid;
        assert!(Counts::parse(v, 1).is_none(), "{field}");
    }
    let mut overlap = counts();
    overlap["trackers"] = json!(32);
    overlap["ads"] = json!(32);
    assert!(Counts::parse(overlap, 1).is_some());
}

#[test]
fn website_scope_defaults_to_tab_and_home_to_window() {
    assert!(Scope::select("", false) == Some(Scope::Tab));
    assert!(Scope::select("", true) == Some(Scope::Window));
    assert!(Scope::select("tab", true).is_none());
    assert!(Scope::select("window", false) == Some(Scope::Window));
    assert!(Scope::select("tab:99", false).is_none());
    let home = panel::base(Scope::Window, true, "");
    assert_eq!(home.rows[0].buttons.len(), 1);
    assert_eq!(home.rows[0].buttons[0].action, "window");
}

#[test]
fn only_loaded_regular_pages_from_this_profile_and_window_are_eligible() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, _) = crate::coordinator::tests::plain_app();
    let state = app.shown_state();
    let window = state.focus_order[0].clone();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
    let origin = Origin {
        window,
        profile,
        tab: TabId::new("source"),
    };
    let make = |url: &str| {
        Tab::new(
            origin.tab.clone(),
            origin.window.clone(),
            origin.profile.clone(),
            url,
            1,
        )
    };
    for url in [
        "file:///tmp/secret",
        "yukon://settings",
        "https://u:p@river.test/",
    ] {
        assert!(!eligible(&state, &origin, &make(url)));
    }
    for mask in 0..1024 {
        let mut tab = make(URL);
        if mask & 1 != 0 {
            tab.profile_id = ProfileId::new("other");
        }
        if mask & 2 != 0 {
            tab.profile_id = ProfileId::incognito(&origin.window, &origin.profile);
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
        if mask & 32 != 0 {
            tab.window_id = WindowId::new("other");
        }
        if mask & 512 != 0 {
            tab.live.account = Some(yukon_state::tabs::TabAccount {
                id: origin.tab.clone(),
                number: 1,
                site: "river.test".to_owned(),
            });
        }
        tab.live.peek = mask & 64 != 0;
        tab.live.loading = mask & 128 != 0;
        tab.live.discarded = mask & 256 != 0;
        assert_eq!(eligible(&state, &origin, &tab), mask == 0, "case {mask}");
    }
}

#[test]
fn snapshot_sends_only_tab_ids_and_invalidates_after_a_same_url_reload() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock) = crate::coordinator::tests::plain_app();
    let state = app.shown_state();
    let window = state.focus_order[0].clone();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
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
            ..Default::default()
        },
    })
    .unwrap();
    let home = open(None);
    let origin = Origin {
        window,
        profile,
        tab: home,
    };
    let snapshot = Snapshot::new(&app, &origin, Scope::Window).unwrap();
    assert_eq!(snapshot.pages.len(), 1);
    assert!(
        snapshot
            .expression()
            .ends_with(&format!(")([{}])", snapshot.pages[0].chrome))
    );
    assert!(!snapshot.expression().contains("river.test"));
    let script = crate::content_blocker::scripts::prelude(
        false,
        crate::content_blocker::scripts::EXTENSION_ID,
        5000,
        &snapshot.expression(),
    );
    assert!(crate::page_script::posts_its_result(&script));
    assert!(crate::page_script::posts_only_strings(&script));
    let c = Counts::parse(counts(), 1).unwrap();
    let report = panel::report(Scope::Tab, false, &snapshot, &c);
    assert_eq!(report.rows[0].buttons[0].action, "tab");
    assert_eq!(report.rows[0].buttons[1].action, "window");
    assert_eq!(
        report
            .rows
            .iter()
            .filter_map(|row| row.meter)
            .collect::<Vec<_>>(),
        [25, 56, 34, 58]
    );
    assert_eq!(report.rows[1].detail, "32 / 128 · 25 %");
    assert_eq!(report.rows[2].detail, "18 / 32 · EasyPrivacy");
    let empty = Counts::parse(
        json!({
            "tabs":1, "paused":1, "total":0, "blocked":0, "third":0,
            "thirdBlocked":0, "trackers":null, "ads":0
        }),
        1,
    )
    .unwrap();
    let report = panel::report(Scope::Window, true, &snapshot, &empty);
    assert!(report.rows.iter().all(|row| row.meter.is_none()));
    assert_eq!(report.rows[1].title, t("Filtering paused"));
    assert!(report.rows[3].detail.contains("EasyPrivacy"));
    let mut extremes = counts();
    extremes["total"] = json!(10000);
    extremes["third"] = json!(0);
    extremes["thirdBlocked"] = json!(0);
    let parsed = Counts::parse(extremes, 1).unwrap();
    let report = panel::report(Scope::Tab, false, &snapshot, &parsed);
    assert_eq!(report.rows[1].detail, "32 / 10000 · <1 %");
    assert_eq!(report.rows[4].meter, None);
    mock.set_committed_page(target, URL).unwrap();
    assert!(Snapshot::new(&app, &origin, Scope::Window).as_ref() != Some(&snapshot));
    mock.set_page(target, "https://changed.test/", false)
        .unwrap();
    assert!(
        Snapshot::new(&app, &origin, Scope::Window)
            .unwrap()
            .pages
            .is_empty()
    );
}
