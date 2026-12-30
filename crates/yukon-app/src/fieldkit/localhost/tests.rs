use super::*;
use address::Address;
use futures::executor::block_on;
use ports::Listener;
use projects::source;
use yukon_state::tabs::Tab;

fn origin() -> Origin {
    Origin {
        window: WindowId::new("w"),
        profile: ProfileId::default_profile(),
        tab: TabId::new("hub"),
    }
}

fn tab(url: &str) -> Tab {
    Tab::new(TabId::new("tab"), origin().window, origin().profile, url, 0)
}

fn listener() -> Listener {
    Listener {
        port: 5173,
        runtime: "node",
        pid: 42,
        v6: false,
    }
}

fn empty() -> Book {
    Book::empty("a".repeat(64))
}

#[test]
fn accepts_only_local_roots_and_names_without_implicit_navigation() {
    for (input, expected, port, name) in [
        ("3000 Проект", "http://localhost:3000", 3000, "Проект"),
        (":5173", "http://localhost:5173", 5173, ""),
        ("LOCALHOST:4200", "http://localhost:4200", 4200, ""),
        ("https://localhost:443/", "https://localhost", 443, ""),
        ("https://[::1]:8443", "https://[::1]:8443", 8443, ""),
        ("[::1]", "http://[::1]", 80, ""),
        ("127.0.0.1:8080 工具", "http://127.0.0.1:8080", 8080, "工具"),
        ("http://127.0.0.1:80/", "http://127.0.0.1", 80, ""),
    ] {
        let (address, label) = address::input(input).unwrap();
        assert_eq!(
            (address.site.as_str(), address.port, label),
            (expected, port, name)
        );
    }
    for value in [
        "",
        "0",
        ":0",
        "65536",
        "127.1:3000",
        "2130706433:3000",
        "https://127.000.0.1",
        "127.0.0.2",
        "0.0.0.0",
        "localhost.",
        "localhost:",
        "localhost:+443",
        "192.168.10.1:3000",
        "file:///localhost",
        "http://localhost:80@other.test",
        "http://a:p@localhost",
        "https://@localhost",
        "localhost.example.org",
        "http://localhost:3000?auth=token",
        "http://localhost/account",
        "localhost#secret",
        "http://local%68ost",
        "https://localhost\\@evil",
        "http://localhost:3000/../",
        "localhost:3000 key=secret",
        "localhost:3000\nhttp://other.test",
        "3000 \u{202e}abc",
        "https://[::ffff:127.0.0.1]:3000",
        "ftp://localhost:21",
        "yukon://localhost:3000",
    ] {
        assert!(address::input(value).is_none(), "{value}");
    }
    assert!(address::input(&format!("3000 {}", "a".repeat(61))).is_none());
}

#[test]
fn only_regular_loopback_tabs_in_the_active_profile_are_offered() {
    let key = RandomState::new();
    for other_profile in [false, true] {
        for other_window in [false, true] {
            for ghost in [false, true] {
                for peek in [false, true] {
                    let mut page = tab("http://localhost:3000/route");
                    if other_profile {
                        page.profile_id = ProfileId::new("other");
                    }
                    if other_window {
                        page.window_id = WindowId::new("other");
                    }
                    if ghost {
                        page.live.ghost_url = Some(page.url.clone());
                    }
                    page.live.peek = peek;
                    assert_eq!(
                        source(&page, &origin(), &key).is_some(),
                        !(other_profile || other_window || ghost || peek)
                    );
                }
            }
        }
    }
    let mut private = tab("http://localhost:3000");
    private.profile_id = ProfileId::incognito(&origin().window, &origin().profile);
    assert!(source(&private, &origin(), &key).is_none());
    let mut isolated = tab("https://127.0.0.1:8443");
    isolated.container_id = Some(yukon_state::ContainerId::new("work"));
    assert!(source(&isolated, &origin(), &key).is_none());
    isolated.container_id = None;
    isolated.live.account = Some(yukon_state::tabs::TabAccount {
        id: isolated.id.clone(),
        number: 1,
        site: isolated.url.clone(),
    });
    assert!(source(&isolated, &origin(), &key).is_none());
    for raw in [
        "https://example.test",
        "https://localhost:3000/?token=value",
        "http://localhost:3000/login",
        "http://name@127.0.0.1:3000",
        "http://[2001:db8::1]:3000",
        "http://localhost.example.test",
        "https://cloud.example.test/?url=http://localhost",
        "file:///localhost",
    ] {
        assert!(source(&tab(raw), &origin(), &key).is_none());
    }
    let mut page = tab("http://localhost:3000/personal?view=private#hidden");
    page.title = "private".to_owned();
    let item = source(&page, &origin(), &key).unwrap();
    let mut book = empty();
    let items = list(&book, &[item], &[], &key, 1);
    let shown = panel(&items, false, true, "", 0);
    assert!(shown.rows[1].buttons[0].action.starts_with("open:"));
    assert_eq!(items[0].tab.as_ref().unwrap().0, page.id);
    change(
        &mut book,
        &items,
        &shown.rows[1].buttons[1].action,
        "private",
    )
    .unwrap();
    let data = format!("{shown:?} {}", serde_json::to_string(&book).unwrap());
    for secret in ["personal", "private", "hidden"] {
        assert!(!data.contains(secret));
    }
    assert_eq!(book.saved[0].site, "http://localhost:3000");
    assert!(book.saved[0].name.is_empty());
}

#[test]
fn actions_require_a_current_tab_favorite_or_listener() {
    let key = RandomState::new();
    let mut book = empty();
    let initial = list(&book, &[], &[listener()], &key, 1);
    let token = initial[0].token.to_string();
    assert!(selected(&initial, &token).is_ok());
    let other = Listener {
        pid: 43,
        ..listener()
    };
    assert!(selected(&list(&book, &[], &[other], &key, 1), &token).is_err());
    assert!(selected(&list(&book, &[], &[listener()], &key, 2), &token).is_err());
    assert!(selected(&list(&book, &[], &[], &key, 1), &token).is_err());
    assert!(selected(&initial, "http://localhost:5173").is_err());
    let page = tab("http://localhost:5173/path");
    let tabs = [source(&page, &origin(), &key).unwrap()];
    let items = list(&book, &tabs, &[listener()], &key, 1);
    assert_eq!(items.len(), 1);
    assert!(selected(&items, &token).is_err());
    let tab_token = items[0].token.to_string();
    let mut new_page = page;
    new_page.page.nav_seq += 1;
    let new_tabs = [source(&new_page, &origin(), &key).unwrap()];
    let changed = list(&book, &new_tabs, &[listener()], &key, 1);
    assert!(selected(&changed, &tab_token).is_err());
    change(&mut book, &items, &format!("pin:{tab_token}"), "").unwrap();
    let saved = list(&book, &tabs, &[listener()], &key, 1);
    assert_eq!(saved.len(), 1);
    assert!(selected(&saved, &tab_token).is_err());
    let remove = format!("remove:{}", saved[0].token);
    change(&mut book, &saved, "add", "5173 Client").unwrap();
    assert!(change(&mut book, &saved, &remove, "").is_err());
    assert_eq!(book.saved.len(), 1);
    assert_eq!(book.saved[0].name, "Client");
}

#[test]
fn favorites_are_bounded_isolated_and_validated_before_writes() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = empty();
    for index in 0..archive::MAX_SAVED {
        change(&mut book, &[], "add", &(3000 + index).to_string()).unwrap();
    }
    assert!(change(&mut book, &[], "add", "9999").is_err());
    change(&mut book, &[], "add", "3000 重命名").unwrap();
    let items = list(&book, &[], &[], &RandomState::new(), 0);
    let first = panel(&items, false, true, "", 0);
    assert_eq!(first.rows.len(), 7);
    assert_eq!(first.rows[0].buttons[1].action, "page:1");
    let last = panel(&items, false, true, "", usize::MAX);
    assert_eq!(last.rows.len(), 5);
    assert_eq!(last.rows[0].buttons[1].action, "page:9");
    book.write(dir.path()).unwrap();
    let primary = "a".repeat(64);
    let other = "b".repeat(64);
    assert!(
        Book::read(dir.path(), other.clone())
            .unwrap()
            .saved
            .is_empty()
    );
    assert_eq!(
        Book::read(dir.path(), primary.clone()).unwrap().saved[0].name,
        "重命名"
    );
    let folder = dir.path().join("LocalProjects");
    let file = folder.join(format!("{primary}.json"));
    let old = std::fs::read(&file).unwrap();
    std::fs::write(folder.join(format!("{other}.json")), &old).unwrap();
    assert!(Book::read(dir.path(), other).is_err());
    assert!(Book::read(dir.path(), "../profile".to_owned()).is_err());
    for site in [
        "https://other.test",
        "http://localhost:3000?a=b",
        "http://127.1",
    ] {
        book.saved[0].site = site.to_owned();
        assert!(book.write(dir.path()).is_err());
    }
    assert_eq!(std::fs::read(&file).unwrap(), old);
    std::fs::write(&file, "{").unwrap();
    assert!(Book::read(dir.path(), primary.clone()).is_err());
    std::fs::write(&file, vec![b' '; 64 * 1024 + 1]).unwrap();
    assert!(Book::read(dir.path(), primary).is_err());
}

#[cfg(unix)]
#[test]
fn archive_never_follows_a_redirected_folder() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("LocalProjects")).unwrap();
    assert!(empty().write(dir.path()).is_err());
    assert!(Book::read(dir.path(), "a".repeat(64)).is_err());
    assert_eq!(std::fs::read_dir(other.path()).unwrap().count(), 0);
}

#[test]
fn reports_only_matching_socket_families_and_keeps_manual_https() {
    let mut book = empty();
    let server = listener();
    let address = Address::from_url("https://[::1]:5173").unwrap();
    assert!(!address.matches(&server));
    assert!(address.matches(&Listener { v6: true, ..server }));
    change(&mut book, &[], "add", "https://localhost:5173 Frontend").unwrap();
    let debug = Listener {
        port: 9229,
        ..server
    };
    let items = list(&book, &[], &[server, debug], &RandomState::new(), 0);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].address.site, "https://localhost:5173");
    let shown = panel(&items, true, true, "", 0);
    assert_eq!(shown.rows[1].title, "Frontend");
    assert!(shown.rows[1].detail.contains(t("Port open")));
    let items = list(&book, &[], &[], &RandomState::new(), 0);
    assert!(
        panel(&items, false, true, "", 0).rows[1]
            .detail
            .contains(t("Port status unknown"))
    );
    assert!(
        panel(&items, true, true, "", 0).rows[1]
            .detail
            .contains(t("No matching server found"))
    );
}

#[test]
fn hub_saves_reloads_clears_stale_actions_and_opens_only_on_request() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let dir = tempfile::tempdir().unwrap();
    let (app, _mock) = crate::coordinator::tests::unstarted_app_with(
        "local-projects",
        crate::CoordinatorConfig {
            data_dir: Some(dir.path().to_owned()),
            ..Default::default()
        },
    );
    app.start();
    app.pump();
    let initial = app.shown_state();
    let window = &initial.focus_order[0];
    let profile = &initial.windows[window].profile_id;
    app.dispatch_action(Action::NewTab {
        window: window.clone(),
        tab: NewTab::default(),
    })
    .unwrap();
    app.reconcile();
    let request = |action: &str, body: &str| {
        block_on(run_with(
            &app,
            window,
            profile,
            action,
            body,
            Discovery::Fixture(vec![listener()]),
        ))
    };
    let before = app
        .shown_state()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    assert!(!request("add", "https://other.test").clear_input);
    let added = request("add", "3000 Demo");
    assert!(added.clear_input);
    assert_eq!(added.rows[1].title, "Demo");
    let stale = &added.rows[1].buttons[1].action;
    clear(&mut app.fieldkit.localhost.lock(), |_| true);
    request(stale, "");
    let loaded = request("", "");
    assert_eq!(loaded.rows[1].title, "Demo");
    request(&loaded.rows[1].buttons[1].action, "");
    let empty = request("", "");
    assert_eq!(empty.rows.len(), 2);
    assert_eq!(
        app.shown_state().active_tab(window.as_str()).unwrap().id,
        before
    );
    let pinned = request(&empty.rows[1].buttons[1].action, "");
    request(&pinned.rows[1].buttons[0].action, "");
    app.reconcile();
    let browser = app.shown_state();
    let opened = browser.active_tab(window.as_str()).unwrap();
    assert_ne!(opened.id, before);
    assert_eq!(opened.url, "http://127.0.0.1:5173/");
    assert_eq!(opened.profile_id, *profile);
}
