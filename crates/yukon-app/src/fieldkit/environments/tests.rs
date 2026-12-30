use super::*;
use yukon_state::TabId;
use yukon_state::tabs::{SecurityState, Tab};

fn origin() -> Origin {
    Origin {
        window: WindowId::new("w"),
        profile: ProfileId::default_profile(),
        tab: TabId::new("home"),
    }
}

fn tab(url: &str) -> Tab {
    Tab::new(TabId::new("web"), origin().window, origin().profile, url, 0)
}

fn page(url: &str) -> Option<Page> {
    Page::from(&tab(url), &origin(), &RandomState::new(), 1)
}

fn config() -> Book {
    let dir = tempfile::tempdir().unwrap();
    let mut book = Book::read(dir.path(), "a".repeat(64)).unwrap();
    book.apply("create", "Northwind").unwrap();
    for (slot, site) in [
        "http://localhost:3000",
        "https://staging.example.test:8443",
        "https://example.test",
    ]
    .into_iter()
    .enumerate()
    {
        let revision = book.projects[0].revision;
        book.apply(&format!("save:{revision}:{slot}"), site)
            .unwrap();
    }
    book
}

#[test]
fn accepts_explicit_loopback_or_https_origins_only() {
    for site in [
        "http://localhost",
        "https://api.localhost:4000",
        "http://127.0.0.2:5173",
        "http://[::1]:4000",
    ] {
        assert_eq!(Slot::Local.origin(site).as_deref(), Some(site));
        assert!(Slot::Production.origin(site).is_none());
    }
    for site in ["https://EXAMPLE.test:443/", "https://example.test"] {
        assert_eq!(
            Slot::Staging.origin(site).as_deref(),
            Some("https://example.test")
        );
        assert!(Slot::Local.origin(site).is_none());
    }
    for invalid in [
        "",
        "//example.test",
        "example.test",
        "https://@example.test",
        "https://a:b@example.test",
        "https://example.test/#",
        "https://example.test?",
        "https://example.test/path/..",
        "https://example.test/%2e",
        "https://example.test:",
        "https://example.test:0",
        "http://127.1",
        "http://2130706433",
        "http://0177.0.0.1",
        "https://[::ffff:127.0.0.1]",
        "https://localhost.",
        "https://bad-.test",
        "https://example..test",
        "https://*.test",
        "https://exa\u{200b}mple.test",
        "https://example.test\\@another.test",
        "https://%61.test",
        "http://example.test",
        "http://localhost.bad.test",
        "javascript:alert(1)",
        "file:///Users",
        "yukon://settings",
        "https:////example.test",
    ] {
        assert!(
            !Slot::ALL
                .into_iter()
                .any(|slot| slot.origin(invalid).is_some()),
            "{invalid}"
        );
    }
}

#[test]
fn carries_the_path_exactly_and_never_uses_an_absolute_path_as_a_host() {
    let book = config();
    let project = &book.projects[0];
    for path in [
        "/",
        "/docs/42/",
        "/a+b/c%20d%2Fe",
        "/%D0%93%D0%B0%D0%B2%D0%B0%D0%BD%D1%8C",
        "//another.test/x",
    ] {
        for from in Slot::ALL {
            let item = page(&format!(
                "{}{path}?token=private#identity",
                project.get(from).unwrap()
            ))
            .unwrap();
            for to in Slot::ALL {
                let expected = (to != from).then(|| format!("{}{path}", project.get(to).unwrap()));
                assert_eq!(item.target(project, to), expected);
            }
        }
    }
    for site in [
        "https://example.test.evil",
        "https://other.example.test",
        "https://example.test:8443",
    ] {
        assert!(page(site).unwrap().target(project, Slot::Local).is_none());
    }
}

#[test]
fn skips_sensitive_ambiguous_and_private_sources_and_invalidates_changed_tabs() {
    for path in [
        "/auth/user",
        "/api%5Fkey/123",
        "/%74oken/abcd",
        "/reset/123",
        "/login",
        "/s%2Foauth",
        "/verify/123",
        "/secret/123",
        "/a%3Fb",
        "/%2500",
        "/%00",
        "/%g1",
        "/%0A",
        "/a/../b",
        "/a%40b.test",
        "/%E2%80%AE",
        "/a;session=1",
    ] {
        assert!(
            page(&format!("https://example.test{path}")).is_none(),
            "{path}"
        );
    }
    for url in [
        "https://user@example.test/foo",
        "file:///tmp/x",
        "https://@example.test/",
        "http://remote.test",
    ] {
        assert!(page(url).is_none(), "{url}");
    }
    let tokens = RandomState::new();
    let original = tab("https://example.test/post?draft=private");
    let source = |tab: &Tab| Page::from(tab, &origin(), &tokens, 1).map(|p| p.token);
    let identity = source(&original);
    assert!(identity.is_some());
    for flag in 0..10 {
        let mut tab = original.clone();
        match flag {
            0 => tab.live.loading = true,
            1 => tab.live.peek = true,
            2 => tab.live.security = SecurityState::Dangerous,
            3 => tab.live.discarded = true,
            4 => tab.live.ghost_url = Some(tab.url.clone()),
            5 => tab.profile_id = ProfileId::new("other"),
            6 => tab.window_id = WindowId::new("other"),
            7 => tab.url.push_str("#fragment"),
            8 => tab.page.renew(),
            _ => tab.live.window_generation += 1,
        }
        let changed = source(&tab);
        if flag < 7 {
            assert_eq!(changed, None);
        }
        assert_ne!(changed, identity);
    }
}

#[test]
fn rejects_stale_configuration_and_keeps_projects_independent() {
    let mut book = config();
    let id = book.projects[0].revision;
    assert!(book.apply("create", "NORTHWIND").is_err());
    assert!(book.apply("create", "https://example.test?secret").is_err());
    assert!(book.apply("create", "\u{202e}wrong").is_err());
    assert!(book.apply("create", &"a".repeat(65)).is_err());
    assert!(
        book.apply(&format!("save:{id}:1"), "https://EXAMPLE.test:443/")
            .is_err()
    );
    let old = format!("save:{id}:1");
    assert!(book.apply(&old, "").is_err());
    book.apply(&format!("remove:{id}:1"), "").unwrap();
    assert!(book.apply(&old, "https://obsolete.test").is_err());
    assert!(book.projects[0].get(Slot::Staging).is_none());
    book.apply("create", "Вторая среда").unwrap();
    let second = book.projects[0].revision;
    book.apply(&format!("name:{second}"), "北风").unwrap();
    assert_eq!(book.projects[0].name, "北风");
    let second = book.projects[0].revision;
    book.apply(&format!("delete:{second}"), "").unwrap();
    assert_eq!(book.projects.len(), 1);
    assert_eq!(book.projects[0].name, "Northwind");
    for i in 1..32 {
        book.apply("create", &format!("Project {i}")).unwrap();
    }
    assert!(book.apply("create", "Too many").is_err());
}

#[test]
fn only_persists_named_origins_with_an_exact_owner_and_valid_schema() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let book = config();
    let key = book.owner.clone();
    book.write(root).unwrap();
    let loaded = Book::read(root, key.clone()).unwrap();
    assert_eq!(loaded.projects[0].revision, book.projects[0].revision);
    let file = root.join(format!("Environments/{key}.json"));
    let bytes = std::fs::read(&file).unwrap();
    let other = "b".repeat(64);
    assert!(Book::read(root, other.clone()).unwrap().projects.is_empty());
    std::fs::write(file.with_file_name(format!("{other}.json")), &bytes).unwrap();
    assert!(Book::read(root, other).is_err());
    assert!(Book::read(root, "../bad".to_owned()).is_err());
    for flag in 0..4 {
        let mut data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        match flag {
            0 => data["version"] = 2.into(),
            1 => data["projects"][0]["sites"][2] = "https://other.test/token".into(),
            2 => data["projects"][0]["url"] = "https://other.test".into(),
            _ => data["projects"][0]["sites"][0] = "https://external.test".into(),
        }
        std::fs::write(&file, data.to_string()).unwrap();
        assert!(Book::read(root, key.clone()).is_err());
    }
    std::fs::write(&file, vec![0; 128 * 1024 + 1]).unwrap();
    assert!(Book::read(root, key).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_redirected_settings_folders() {
    let root = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let book = config();
    std::os::unix::fs::symlink(other.path(), root.path().join("Environments")).unwrap();
    assert!(book.write(root.path()).is_err());
    assert!(Book::read(root.path(), book.owner).is_err());
    assert_eq!(std::fs::read_dir(other.path()).unwrap().count(), 0);
}

#[test]
fn shortcuts_prefill_only_the_origin_and_selection_pages_are_bounded() {
    let book = config();
    let id = book.projects[0].revision.to_string();
    let pages: Vec<_> = (0..12)
        .map(|i| page(&format!("https://example.test/posts/{i}?token=private")).unwrap())
        .collect();
    let first = panel::show(&book, &pages, &["tabs", &id, "0"]).unwrap();
    assert_eq!(
        first
            .rows
            .iter()
            .filter(|row| row.detail.contains("/posts/"))
            .count(),
        8
    );
    let second = panel::show(&book, &pages, &["tabs", &id, "8"]).unwrap();
    assert_eq!(
        second
            .rows
            .iter()
            .filter(|row| row.detail.contains("/posts/"))
            .count(),
        4
    );
    let candidate = page("https://qa.example.test/account?token=private#login").unwrap();
    let key = candidate.token.to_string();
    let prefill = panel::show(&book, &[candidate], &["fill", &id, "1", &key]).unwrap();
    assert_eq!(prefill.prompt.unwrap().value, "https://qa.example.test");
    assert_eq!(
        book.projects[0].get(Slot::Staging),
        Some("https://staging.example.test:8443")
    );
    assert!(panel::show(&book, &pages, &["fill", &id, "1", &key]).is_err());
    assert!(!format!("{first:?}").contains("private"));
}

#[test]
fn retry_keeps_editable_names_and_origins_without_echoing_url_secrets() {
    let mut book = config();
    let id = book.projects[0].revision;
    let edit = format!("save:{id}:1");
    let retry = |book: &mut Book, action: &str, input: &str| {
        let message = book.apply(action, input).unwrap_err();
        let panel = panel::retry(book, &[], action, input, message).unwrap();
        assert!(panel.message.contains(message));
        let prompt = panel.prompt.unwrap();
        assert_eq!(prompt.submit, action);
        prompt.value
    };
    for text in [
        "http://staging.example.test",
        "example.test:8080",
        "https://example.test/preview",
        "https://example.test",
    ] {
        assert_eq!(retry(&mut book, &edit, text), text);
    }
    assert_eq!(retry(&mut book, "create", "Northwind"), "Northwind");
    assert_eq!(
        retry(&mut book, &format!("name:{id}"), &"М".repeat(65)),
        "М".repeat(65)
    );
    for text in [
        "https://stage.test/?token=hidden",
        "https://name:hidden@staging.example.test",
        "https://stage.test/#hidden",
        "https://stage.test/reset/hidden",
        "https://stage.test/%74oken/hidden",
        "https://stage.test/secret/hidden",
        "https://stage.test/auth/hidden",
        "https://stage.test/ghp_hidden",
        "https://stage.test/eyJhidden.hidden.hidden",
        "https://stage.test/Bearer hidden",
        "https://stage.test:0\nX-API-Key: hidden",
    ] {
        assert_eq!(
            retry(&mut book, &edit, text),
            "https://staging.example.test:8443"
        );
    }
    assert_eq!(
        retry(
            &mut book,
            "create",
            "https://name:password@other.test?key=hidden"
        ),
        ""
    );
    assert_eq!(book.projects[0].revision, id);
    book.apply(&format!("name:{id}"), "Changed").unwrap();
    assert!(panel::retry(&book, &[], &edit, "http://example.test", stale()).is_err());
}
