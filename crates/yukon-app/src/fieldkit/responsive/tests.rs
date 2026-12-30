use super::*;
use yukon_state::model::TabPage;
use yukon_state::tabs::{SecurityState, TabAccount};

fn origin() -> Origin {
    Origin {
        window: WindowId::new("main"),
        profile: ProfileId::default_profile(),
        tab: TabId::new("tools"),
    }
}

fn tab(url: &str) -> Tab {
    let owner = origin();
    Tab::new(TabId::new("source"), owner.window, owner.profile, url, 1)
}

#[test]
fn filter_retains_public_articles_and_local_development_pages_only() {
    for url in [
        "https://example.org/",
        "https://example.org/river/part-2",
        "https://example.org/%D1%8F",
        "http://localhost:3000/",
        "http://127.0.0.1:8080/demo",
        "http://[::1]:8080/demo",
    ] {
        assert!(Source::of(&tab(url), &origin()).is_some(), "{url}");
    }
    for url in [
        "yukon://settings/passwords",
        "https://a:b@example.org/",
        "file:///local",
        "data:text/html,test",
        "javascript:alert(1)",
        "http://localhost:25/",
        "https://example.org/river?a=b",
        "https://example.org/river#private",
        "https://example.org/river#",
        "https://example.org/a%2Flogin",
        "https://example.org/a%252Flogin",
        "https://example.org/%73ign-in.html",
        "https://example.org/verify",
        "https://example.org/reset-password",
        "https://accounts.example.org/",
        "https://auth.example.org/",
        "https://example.org/OAUTH/callback",
        "https://example.org/cookie;session_id=test",
        "https://example.org/alice%40example.org",
        "https://example.org/%00",
        "https://example.org/d8f5fb11-9d6d-42b9-a1f9-b0be00acb8d5",
    ] {
        assert!(Source::of(&tab(url), &origin()).is_none(), "{url}");
    }
}

#[test]
fn source_never_crosses_scope_or_captures_transient_tabs() {
    let origin = origin();
    let url = "https://example.org/";
    for mask in 0..1024 {
        let mut page = tab(url);
        if mask & 1 != 0 {
            page.profile_id = ProfileId::incognito(&origin.window, &origin.profile);
        }
        if mask & 2 != 0 {
            page.live.ghost_url = Some(url.to_owned());
        }
        if mask & 4 != 0 {
            page.live.account = Some(TabAccount {
                id: page.id.clone(),
                number: 1,
                site: url.to_owned(),
            });
        }
        if mask & 8 != 0 {
            page.window_id = WindowId::new("other");
        }
        if mask & 16 != 0 {
            page.id = origin.tab.clone();
        }
        if mask & 32 != 0 {
            page.page = TabPage::ASLEEP;
        }
        if mask & 64 != 0 {
            page.live.security = SecurityState::Dangerous;
        }
        page.live.loading = mask & 128 != 0;
        page.live.discarded = mask & 256 != 0;
        page.live.peek = mask & 512 != 0;
        assert_eq!(
            Source::of(&page, &origin).is_some(),
            mask == 0,
            "case {mask}"
        );
    }
}

#[test]
fn confirmation_and_reload_actions_are_bound_to_this_document_and_home_tab() {
    let mut origin = origin();
    let keys = RandomState::new();
    let address = format!("https://example.org/{}article", "river/".repeat(24));
    let mut source = Source::of(&tab(&address), &origin).unwrap();
    let token = source.token(&keys, &origin, "portrait");
    let accept = source.action(&keys, &origin, "portrait");
    assert_ne!(token, source.token(&keys, &origin, "choose"));
    assert_ne!(token, source.token(&keys, &origin, "landscape"));
    assert!(!accept.contains("example"));
    let prompt = confirm(&source, &keys, &origin);
    assert!(prompt.previews.is_empty());
    assert_eq!(prompt.rows[0].detail, address);
    assert_eq!(prompt.rows.last().unwrap().buttons[0].action, accept);
    let controls = controls(&source, &keys, &origin, true);
    assert_eq!(controls.buttons[1].action, accept);
    assert_eq!(controls.buttons[2].action, "");
    origin.tab = TabId::new("other");
    assert_ne!(token, source.token(&keys, &origin, "portrait"));
    origin.tab = TabId::new("tools");
    source.navigation += 1;
    assert_ne!(token, source.token(&keys, &origin, "portrait"));
    source.navigation -= 1;
    source.address.push_str("/changed");
    assert_ne!(token, source.token(&keys, &origin, "portrait"));
}

#[test]
fn rotating_mobile_views_retains_the_desktop_reference() {
    let dims = |landscape| sizes(landscape).map(|(_, width, height)| (width, height));
    assert_eq!(dims(false), [(390, 844), (768, 1024), (1440, 900)]);
    assert_eq!(dims(true), [(844, 390), (1024, 768), (1440, 900)]);
}

#[test]
fn cleanup_terminates_only_the_target_profiles_requests() {
    let mut state = State::default();
    let home = origin();
    let second = Origin {
        window: WindowId::new("another"),
        profile: ProfileId::new("other"),
        tab: TabId::new("other-tools"),
    };
    let mut add = |owner: &Origin| {
        let (tx, rx) = oneshot::channel();
        state.active.insert(
            owner.window.clone(),
            Active {
                origin: owner.clone(),
                source: Source::of(&tab("https://example.org/"), &home).unwrap(),
                id: Uuid::new_v4(),
                _cancel_on_drop: tx,
            },
        );
        rx
    };
    let mut closed = add(&home);
    let mut running = add(&second);
    clear(&mut state, |profile| profile == &home.profile);
    assert!(closed.try_recv().is_err());
    assert_eq!(running.try_recv(), Ok(None));
    clear(&mut state, |_| true);
    assert!(running.try_recv().is_err());
}
