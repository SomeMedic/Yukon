use super::*;
use yukon_state::TabId;

fn source(url: &str) -> Tab {
    Tab::new(
        TabId::new("tab"),
        WindowId::new("w"),
        ProfileId::default_profile(),
        url,
        0,
    )
}

fn page(url: &str) -> Page {
    page_for(
        &source(url),
        &WindowId::new("w"),
        &ProfileId::default_profile(),
    )
    .unwrap()
}

fn book(path: &std::path::Path) -> Book {
    Book::read(path, digest("owner")).unwrap()
}

#[test]
fn site_and_page_match_only_the_intended_scope() {
    let source = page("https://example.test/a?lang=ru#top");
    let site = draft(
        &format!("site:{}", source.key),
        std::slice::from_ref(&source),
    )
    .unwrap();
    let exact = draft(
        &format!("page:{}", source.key),
        std::slice::from_ref(&source),
    )
    .unwrap();
    for host in [
        "https://example.test",
        "https://example.test:443",
        "https://example.test:4430",
        "http://example.test",
        "https://example.test.evil",
        "https://sub.example.test",
    ] {
        for tail in ["/a?lang=ru#top", "/a?lang=ru", "/a?lang=en#top", "/b", "/"] {
            let item = page(&format!("{host}{tail}"));
            let same_site = matches!(host, "https://example.test" | "https://example.test:443");
            assert_eq!(site.matches(&item), same_site);
            assert_eq!(exact.matches(&item), same_site && tail == "/a?lang=ru#top");
        }
    }
}

#[test]
fn source_identity_includes_window_profile_navigation_and_privacy() {
    let window = WindowId::new("w");
    let owner = ProfileId::default_profile();
    for foreign in [false, true] {
        for other in [false, true] {
            for ghost in [false, true] {
                for peek in [false, true] {
                    let mut tab = source("https://example.test");
                    if foreign {
                        tab.profile_id = ProfileId::new("foreign");
                    }
                    if other {
                        tab.window_id = WindowId::new("different");
                    }
                    if ghost {
                        tab.live.ghost_url = Some(tab.url.clone());
                    }
                    tab.live.peek = peek;
                    assert_eq!(
                        page_for(&tab, &window, &owner).is_some(),
                        !(foreign || other || ghost || peek)
                    );
                }
            }
        }
    }
    for raw in [
        "file:///tmp/test",
        "https://a:pw@example.test",
        "https://example.test/?token=abc",
        "yukon://settings",
    ] {
        assert!(page_for(&source(raw), &window, &owner).is_none());
    }
    let mut tab = source("https://example.test/a");
    let before = page_for(&tab, &window, &owner).unwrap();
    tab.page.nav_seq += 1;
    let after = page_for(&tab, &window, &owner).unwrap();
    assert!(draft(&format!("page:{}", before.key), &[after]).is_none());
}

#[test]
fn saves_reloads_finds_edits_and_deletes_without_overwriting_other_windows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let pages = [page("https://example.test/guide?q=PRIVATE#FRAGMENT")];
    let mut library = book(path);
    let start = panel::list(&library, &pages, "", "");
    let open = &start.rows.last().unwrap().buttons[0].action;
    let save = panel::show(&library, &pages, open, "")
        .unwrap()
        .editor
        .unwrap()
        .save;
    library.change(&save, "  Долина\nЮкона  ", &pages).unwrap();
    library.write(path).unwrap();
    let mut library = book(path);
    let raw = serde_json::to_string(&library).unwrap();
    assert!(!raw.contains("PRIVATE") && !raw.contains("FRAGMENT"));
    assert!(Book::read(path, digest("other")).unwrap().notes.is_empty());
    let row = panel::list(&library, &[], "search", "ЮКОНА").rows.remove(1);
    let edit = panel::show(&library, &[], &row.buttons[0].action, "")
        .unwrap()
        .editor
        .unwrap();
    assert_eq!(edit.text, "Долина\nЮкона");
    let stale = format!("remove:{}", library.notes[0].revision);
    library.change(&edit.save, "Kluane", &[]).unwrap();
    assert!(library.change(&edit.save, "stale", &[]).is_err());
    assert!(library.change(&stale, "", &[]).is_err());
    assert_eq!(library.notes[0].text, "Kluane");
    let delete = format!("delete:{}", library.notes[0].revision);
    let confirm = panel::show(&library, &[], &delete, "").unwrap();
    assert_eq!(library.notes.len(), 1);
    library
        .change(&confirm.rows[0].buttons[1].action, "", &[])
        .unwrap();
    library.write(path).unwrap();
    assert!(book(path).notes.is_empty());
}

#[test]
fn bounded_storage_rejects_bad_data_instead_of_overwriting_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let pages = [page("https://example.test/")];
    let action = format!("site:{}", pages[0].key);
    let mut library = book(path);
    for invalid in [" \n ", "aa\0bb", &"ю".repeat(4097)] {
        assert!(library.change(&action, invalid, &pages).is_err());
    }
    for i in 0..archive::LIMIT {
        library
            .change(&action, &format!("note {i}"), &pages)
            .unwrap();
    }
    assert!(library.change(&action, "overflow", &pages).is_err());
    library.write(path).unwrap();
    assert_eq!(book(path).notes.len(), archive::LIMIT);
    let file = path.join("Notes").join(format!("{}.json", digest("owner")));
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(
        file.with_file_name(format!("{}.json", digest("other"))),
        bytes,
    )
    .unwrap();
    assert!(Book::read(path, digest("other")).is_err());
    std::fs::write(&file, "{").unwrap();
    assert!(Book::read(path, digest("owner")).is_err());
    assert_eq!(std::fs::read(file).unwrap(), b"{");
    assert!(Book::read(path, "../elsewhere".to_owned()).is_err());
}

#[cfg(unix)]
#[test]
fn notes_do_not_follow_redirected_storage() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("Notes")).unwrap();
    assert!(Book::read(dir.path(), digest("owner")).is_err());
    assert!(book(other.path()).write(dir.path()).is_err());
    assert_eq!(std::fs::read_dir(other.path()).unwrap().count(), 0);
}

#[test]
fn notes_are_scoped_to_the_active_panel_and_reload_after_a_session_reset() {
    use futures::executor::block_on;
    use yukon_state::NewTab;
    let _scope = crate::control_scope::ControlScope::isolated();
    let dir = tempfile::tempdir().unwrap();
    let (app, _mock) = crate::coordinator::tests::unstarted_app_with(
        "site-notes",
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
    let open = |url: Option<&str>| {
        app.dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: url.map(str::to_owned),
                ..NewTab::default()
            },
        })
        .unwrap();
        app.reconcile();
    };
    open(Some("https://parks.example.org/path?query=private"));
    open(None);
    let request =
        |action: &str, body: &str| block_on(run(&app, window, profile, Tool::Notes, action, body));
    let panel = request("", "");
    let source = &panel.rows.last().unwrap().buttons;
    let editor = request(&source[1].action, "").editor.unwrap();
    let saved = request(&editor.save, "Перевал");
    assert!(saved.rows.iter().any(|r| r.title == "Перевал"));
    let stale = request(&source[0].action, "").editor.unwrap();
    open(Some("https://parks.example.org/map"));
    assert!(request(&stale.save, "hidden").editor.is_some());
    open(None);
    clear(&mut app.fieldkit.notes.lock(), |_| true);
    let panel = request("search", "ПЕРЕВАЛ");
    assert!(panel.rows.iter().any(|r| r.title == "Перевал"));
    let key = owner(&app.shown_state(), profile).unwrap();
    assert_eq!(Book::read(dir.path(), key).unwrap().notes.len(), 1);
}
