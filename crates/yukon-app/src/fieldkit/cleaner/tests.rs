use futures::executor::block_on;
use yukon_state::actions::PageUpdate;
use yukon_state::model::TabPage;
use yukon_state::tabs::TabAccount;
use yukon_state::{Action, NewTab, TabId};

use super::*;

const URL: &str =
    "https://kluane.example.org/maps?utm_source=private&map=1+2&fbclid=secret#location";
const CLEAN: &str = "https://kluane.example.org/maps?map=1+2#location";

fn source(address: &str) -> Tab {
    Tab::new(
        TabId::new("source"),
        WindowId::new("main"),
        ProfileId::default_profile(),
        address,
        1,
    )
}

#[test]
fn picker_never_includes_private_foreign_or_unavailable_pages() {
    let origin = Origin {
        tab: TabId::new("home"),
        profile: ProfileId::default_profile(),
        window: WindowId::new("main"),
    };
    for address in [
        "file:///tmp/secret",
        "javascript:alert(1)",
        "yukon://settings",
        "https://user:password@example.org/",
        "https://example.org/space here",
        "https://example.org/\nsecond",
    ] {
        assert!(!eligible(&source(address), &origin), "{address}");
    }
    for mask in 0..1024 {
        let mut tab = source(URL);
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
        tab.live.peek = mask & 32 != 0;
        tab.live.loading = mask & 64 != 0;
        tab.live.discarded = mask & 128 != 0;
        if mask & 256 != 0 {
            tab.window_id = WindowId::new("other");
        }
        if mask & 512 != 0 {
            tab.live.account = Some(TabAccount {
                id: tab.id.clone(),
                number: 1,
                site: "kluane.example.org".into(),
            });
        }
        assert_eq!(eligible(&tab, &origin), mask == 0, "case {mask}");
    }
}

#[test]
fn picker_pages_stay_bounded_and_only_render_the_origin() {
    let tab = source("https://example.org:8443/secret?utm_source=personal#private");
    let tabs: Vec<_> = (0..=PAGE).map(|i| (i + 1, &tab, i as u64)).collect();
    let first = list(&tabs, 0);
    assert_eq!(first.rows.len(), PAGE + 1);
    assert_eq!(first.rows[0].buttons[0].action, "tabs:1");
    assert_eq!(first.rows[1].title, "example.org:8443");
    let last = list(&tabs, usize::MAX);
    assert_eq!(last.rows.len(), 2);
    assert_eq!(last.rows[0].buttons[0].action, "tabs:0");
    assert_eq!(last.rows[1].buttons[0].action, format!("preview:{PAGE}"));
    for secret in ["secret", "personal", "private"] {
        assert!(!format!("{first:?}{last:?}").contains(secret));
    }
}

#[test]
fn signed_and_untagged_links_only_offer_the_original() {
    for url in [
        "https://example.org/archive?X-Amz-Signature=secret&utm_source=private",
        "https://example.org/?q=secret#private",
    ] {
        let panel = link_panel(&source(url), 21, &clean_url_report(url), None);
        assert_eq!(panel.rows.len(), 2);
        assert_eq!(panel.rows[1].buttons[0].action, "original:21");
        assert!(!format!("{panel:?}").contains("secret"));
        assert!(!format!("{panel:?}").contains("private"));
    }
}

fn copies(app: &AppCoordinator) -> Vec<String> {
    app.take_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            crate::coordinator::ShellEffect::Copy(text) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn current_page_and_new_tab_use_explicit_copy_without_navigation_or_retained_urls() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "cleaner",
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
        tab: source.clone(),
        update: PageUpdate {
            loading: Some(false),
            title: Some("private page title".into()),
            ..Default::default()
        },
    })
    .unwrap();
    let go = |action: &str| block_on(run(&app, window, profile, Tool::Cleaner, action, ""));
    let panel = go("");
    assert_eq!(panel.rows[0].title, "kluane.example.org");
    assert_eq!(panel.rows[1].detail, "utm_source · fbclid");
    for secret in ["private", "secret", "location", "map=1"] {
        assert!(!format!("{panel:?}").contains(secret));
    }
    let copy = &panel.rows[1].buttons[0].action;
    let original = &panel.rows[2].buttons[0].action;
    for command in ["copy:", "original:-1", "copy:bogus", "tabs:-1", "tabs:0"] {
        go(command);
    }
    assert!(copies(&app).is_empty());
    go(copy);
    assert_eq!(copies(&app), [CLEAN]);
    go(original);
    assert_eq!(copies(&app), [URL]);
    assert_eq!(
        app.shown_state().active_tab(window.as_str()).unwrap().url,
        URL
    );
    let home = open(None);
    go(copy);
    assert!(copies(&app).is_empty());
    let picker = go("");
    let row = picker
        .rows
        .iter()
        .find(|row| row.title == "kluane.example.org")
        .unwrap();
    let panel = go(&row.buttons[0].action);
    let copy = &panel.rows[1].buttons[0].action;
    go(copy);
    assert_eq!(copies(&app), [CLEAN]);
    assert_eq!(
        app.shown_state().active_tab(window.as_str()).unwrap().id,
        home
    );
    assert_eq!(app.shown_state().tab(source.as_str()).unwrap().url, URL);
    clear(&mut app.fieldkit.cleaner.lock(), |_| true);
    go(copy);
    assert!(copies(&app).is_empty());
    let fresh = go("");
    let row = fresh
        .rows
        .iter()
        .find(|row| row.title == "kluane.example.org")
        .unwrap();
    let preview = go(&row.buttons[0].action);
    let stale = &preview.rows[2].buttons[0].action;
    app.dispatch_action(Action::UpdatePage {
        tab: source,
        update: PageUpdate {
            url: Some("https://kluane.example.org/maps?utm_source=new".into()),
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    go(stale);
    assert!(copies(&app).is_empty());
}
