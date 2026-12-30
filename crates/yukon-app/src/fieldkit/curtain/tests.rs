use futures::executor::block_on;
use yukon_state::actions::PageUpdate;
use yukon_state::model::{Orientation, TabPage};
use yukon_state::tabs::TabAccount;
use yukon_state::{Action, NewTab, ProfileId, TabId};
use yukon_ui::fieldkit::Tool;

use super::*;

const URL: &str = "https://kluane.example.org/maps?key=private#location";

#[test]
fn only_regular_single_ready_web_pages_can_be_presented() {
    let source = |url: &str| {
        Tab::new(
            TabId::new("source"),
            WindowId::new("main"),
            ProfileId::default_profile(),
            url,
            1,
        )
    };
    for url in [
        "",
        "file:///tmp/secret",
        "data:text/html,hi",
        "yukon://settings",
        "chrome://history",
        "https://user:password@example.org/",
    ] {
        assert!(!eligible(&source(url)), "{url}");
    }
    for mask in 0..1024 {
        let mut tab = source(URL);
        if mask & 1 != 0 {
            tab.profile_id = ProfileId::incognito(&tab.window_id, &tab.profile_id);
        }
        if mask & 2 != 0 {
            tab.live.ghost_url = Some(URL.to_owned());
        }
        if mask & 4 != 0 {
            tab.page = TabPage::ASLEEP;
        }
        if mask & 8 != 0 {
            tab.live.security = SecurityState::Dangerous;
        }
        tab.live.peek = mask & 16 != 0;
        tab.live.loading = mask & 32 != 0;
        tab.live.discarded = mask & 64 != 0;
        tab.live.fullscreen = mask & 128 != 0;
        if mask & 256 != 0 {
            tab.live.account = Some(TabAccount {
                id: tab.id.clone(),
                number: 1,
                site: "kluane.example.org".into(),
            });
        }
        if mask & 512 != 0 {
            tab.live.navigation = Some("https://example.org/".into());
        }
        assert_eq!(eligible(&tab), mask == 0, "case {mask}");
    }
}

#[test]
fn one_document_only_until_explicit_reveal_even_after_switch_reload_or_clear() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let directory = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "curtain",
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
    let navigation = app.shown_state().tabs[&source].page.nav_seq;
    let go = |action: &str| {
        block_on(run(
            &app,
            &Request {
                navigation,
                origin: Origin {
                    window: window.clone(),
                    profile: profile.clone(),
                    tab: source.clone(),
                },
                tool: Tool::Curtain,
                action: action.to_owned(),
                generation: app.fieldkit.generation(),
                input: String::new(),
            },
        ))
    };
    assert_eq!(app.curtain(window), None);
    let picker = go("");
    assert_eq!(picker.rows[0].title, "kluane.example.org");
    for secret in ["maps", "key=", "private", "location"] {
        assert!(!format!("{picker:?}").contains(secret));
    }
    let start = &picker.rows[0].buttons[0].action;
    assert!(!go("present:bogus").dismiss);
    mock.set_page(target, "https://kluane.example.org/other", true)
        .unwrap();
    assert!(!go(start).dismiss);
    mock.set_page(target, URL, false).unwrap();
    assert_eq!(app.curtain(window), None);
    assert!(go(start).dismiss);
    assert!(!go(start).dismiss);
    let presenting = Some(Curtain::Present(source.clone(), navigation));
    assert_eq!(app.curtain(window), presenting);
    assert_eq!(app.curtain(&WindowId::new("other")), Some(Curtain::Hidden));
    let other = open(None);
    assert_eq!(app.curtain(window), Some(Curtain::Hidden));
    app.dispatch_action(Action::ActivateTab {
        tab: source.clone(),
    })
    .unwrap();
    assert_eq!(app.curtain(window), presenting);
    mock.set_committed_page(target, URL).unwrap();
    assert_eq!(app.curtain(window), Some(Curtain::Hidden));
    app.fieldkit.clear(|_| true);
    assert_eq!(app.curtain(window), Some(Curtain::Hidden));
    app.end_curtain();
    assert_eq!(app.curtain(window), None);
    assert!(!go(start).dismiss);
    let fresh = go("");
    let again = &fresh.rows[0].buttons[0].action;
    assert!(go(again).dismiss);
    app.end_curtain();
    assert!(!go(again).dismiss);
    let ready = go("");
    assert!(go(&ready.rows[0].buttons[0].action).dismiss);
    app.dispatch_action(Action::SplitTabs {
        tabs: vec![source.clone(), other],
        orientation: Orientation::Horizontal,
    })
    .unwrap();
    app.dispatch_action(Action::ActivateTab {
        tab: source.clone(),
    })
    .unwrap();
    assert_eq!(app.curtain(window), Some(Curtain::Hidden));
    app.end_curtain();
    assert!(go("").rows.is_empty());
    assert_eq!(app.curtain(window), None);
}
