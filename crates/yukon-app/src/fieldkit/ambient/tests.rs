use super::*;
use serde_json::json;
use yukon_state::{Action, NewTab, actions::PageUpdate};

#[test]
fn accepts_only_three_packed_colors_and_a_playback_flag() {
    assert_eq!(
        decode(json!([[0, 0x123456, 0xffffff], true])),
        Some(([0, 0x123456, 0xffffff], true))
    );
    for malformed in [
        json!(null),
        json!([[1, 2], true]),
        json!([[1, 2, 3, 4], false]),
        json!([[1, -1, 2], true]),
        json!([[1, 2, 0x1000000], true]),
        json!([[1, 2, 3], 1]),
        json!([[1, 2, 3], true, "data"]),
    ] {
        assert_eq!(decode(malformed), None);
    }
}

#[test]
fn refuses_stale_or_sensitive_sources_and_defaults_to_off() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, _mock) = crate::coordinator::tests::plain_app();
    let window = app.shown_state().focus_order[0].clone();
    let url = "https://example.test/onscreen";
    let id = app
        .dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.to_string()),
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    app.reconcile();
    app.dispatch_action(Action::UpdatePage {
        tab: id.clone(),
        update: PageUpdate {
            url: Some(url.to_string()),
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    let state = app.shown_state();
    let mut tab = state.tab(id.as_str()).unwrap().as_ref().clone();
    let navigation = tab.page.nav_seq;
    let origin = Origin {
        window,
        profile: tab.profile_id.clone(),
        tab: id,
    };
    assert!(eligible(&tab, navigation));
    assert!(!app.atmosphere(&origin.profile).ambient);
    assert!(source(&app, &origin, navigation).is_none());
    assert!(!eligible(&tab, navigation.wrapping_add(1)));
    tab.live.loading = true;
    assert!(!eligible(&tab, navigation));
    tab.live.loading = false;
    tab.live.discarded = true;
    assert!(!eligible(&tab, navigation));
    tab.live.discarded = false;
    tab.live.peek = true;
    assert!(!eligible(&tab, navigation));
    tab.live.peek = false;
    tab.live.navigation = Some("https://future.test".to_owned());
    assert!(!eligible(&tab, navigation));
    tab.live.navigation = None;
    for url in [
        "file:///tmp/index.html",
        "yukon://settings",
        "https://user@example.test",
    ] {
        tab.url = url.into();
        assert!(!eligible(&tab, navigation));
    }
    tab.url = url.into();
    tab.live.security = SecurityState::Dangerous;
    assert!(!eligible(&tab, navigation));
}
