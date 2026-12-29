use super::*;
use futures::executor::block_on;
use std::sync::Arc;
use yukon_state::model::TabPin;
use yukon_state::profiles::Profile;
use yukon_state::{NewTab, PageUpdate};

const FIRST: &str = "https://a.example/";
const SECOND: &str = "https://b.example/";

fn tab(id: &str, parent: Option<&str>) -> Tab {
    let mut tab = Tab::new(
        TabId::new(id),
        WindowId::new("w"),
        ProfileId::default_profile(),
        FIRST,
        1,
    );
    tab.link_opener_id = parent.map(TabId::new);
    tab
}

fn insert(browser: &mut BrowserState, page: Tab) {
    use yukon_state::windows::{BrowserWindow, WindowKind};
    let id = page.window_id.clone();
    if !browser.windows.contains_key(&id) {
        Arc::make_mut(&mut browser.window_order).push(id.clone());
        let window = BrowserWindow::new(id.clone(), WindowKind::Main, page.profile_id.clone(), 1);
        Arc::make_mut(&mut browser.windows).insert(id.clone(), Arc::new(window));
    }
    let window = Arc::make_mut(Arc::make_mut(&mut browser.windows).get_mut(&id).unwrap());
    if !window.tab_ids.contains(&page.id) {
        window.tab_ids.push(page.id.clone());
    }
    Arc::make_mut(&mut browser.tabs).insert(page.id.clone(), Arc::new(page));
}

fn setup() -> (State, BrowserState) {
    let mut browser = BrowserState::default();
    let profile = Profile::default_profile();
    Arc::make_mut(&mut browser.profiles).insert(profile.id.clone(), Arc::new(profile));
    let source = tab("original", None);
    let copy = tab("copy", None);
    insert(&mut browser, source.clone());
    insert(&mut browser, copy.clone());
    insert(&mut browser, tab("existing", None));
    let mut state = State::default();
    assert_eq!(state.begin(&browser, &source, &copy), Some(1));
    (state, browser)
}

#[test]
fn tracks_nested_links_in_any_order_and_retains_unique_visits_after_tabs_close() {
    let (mut state, mut browser) = setup();
    insert(&mut browser, tab("grandchild", Some("child")));
    insert(&mut browser, tab("child", Some("copy")));
    insert(&mut browser, tab("other", Some("original")));
    insert(&mut browser, tab("existing", Some("copy")));
    observe(&mut state, &browser);
    let branch = &state.branches[&1];
    assert_eq!(
        branch.members.keys().map(TabId::as_str).collect::<Vec<_>>(),
        ["child", "copy", "grandchild"]
    );
    assert_eq!(branch.links.len(), 1);
    let mut child = tab("child", None);
    child.url = SECOND.into();
    child.live.loading = true;
    child.title = "Title from previous page".into();
    insert(&mut browser, child.clone());
    observe(&mut state, &browser);
    assert_eq!(state.branches[&1].links[1].1, SECOND);
    child.url = "https://user:secret@example.org/".into();
    insert(&mut browser, child);
    observe(&mut state, &browser);
    Arc::make_mut(&mut browser.tabs).retain(|key, _| key.as_str() != "child");
    observe(&mut state, &browser);
    let branch = &state.branches[&1];
    assert_eq!(
        branch
            .links
            .iter()
            .map(|(url, _)| url.as_str())
            .collect::<Vec<_>>(),
        [FIRST, SECOND]
    );
    assert_eq!(branch.members.len(), 2);
}

#[test]
fn privacy_restores_and_explicit_separation_are_never_reversed_by_an_observation() {
    for mask in 0..32 {
        let (mut state, mut browser) = setup();
        let mut child = tab("child", Some("copy"));
        if mask & 1 != 0 {
            child.profile_id = ProfileId::new("another")
        }
        if mask & 2 != 0 {
            child.live.ghost_url = Some(SECOND.into())
        }
        if mask & 4 != 0 {
            child.restored_at = Some(100)
        }
        if mask & 8 != 0 {
            child.live.peek = true
        }
        if mask & 16 != 0 {
            child.profile_id = ProfileId::incognito(&child.window_id, &child.profile_id)
        }
        insert(&mut browser, child.clone());
        observe(&mut state, &browser);
        let branch = state.branch(&ProfileId::default_profile(), 1).unwrap();
        assert_eq!(branch.members.remove(&child.id).is_some(), mask == 0);
        insert(&mut browser, tab("child", Some("copy")));
        observe(&mut state, &browser);
        assert!(!state.branches[&1].members.contains_key(&child.id));
    }
}

#[test]
fn sibling_branches_remain_disjoint_even_with_the_same_source_and_urls() {
    for left in [false, true] {
        for right in [false, true] {
            let (mut state, mut browser) = setup();
            let source = browser.tab("original").unwrap().clone();
            let second = tab("second", None);
            insert(&mut browser, second.clone());
            assert_eq!(state.begin(&browser, &source, &second), Some(2));
            for (id, parent, released) in [(1, "copy", left), (2, "second", right)] {
                if released {
                    state
                        .branch(&source.profile_id, id)
                        .unwrap()
                        .members
                        .remove(&TabId::new(parent));
                }
                insert(&mut browser, tab(&format!("child-{id}"), Some(parent)));
            }
            observe(&mut state, &browser);
            for (id, released) in [(1, left), (2, right)] {
                let branch = &state.branches[&id];
                assert_eq!(branch.members.len(), if released { 0 } else { 2 });
                assert_eq!(
                    branch
                        .members
                        .contains_key(&TabId::new(format!("child-{id}"))),
                    !released
                );
                assert!(!branch.members.contains_key(&source.id));
                assert_eq!(branch.links.len(), 1);
            }
        }
    }
}

#[test]
fn a_reassigned_parent_cannot_pass_branch_membership_to_new_tabs() {
    let (mut state, mut browser) = setup();
    let mut copy = tab("copy", None);
    copy.profile_generation += 1;
    insert(&mut browser, copy);
    insert(&mut browser, tab("child", Some("copy")));
    observe(&mut state, &browser);
    assert!(state.branches[&1].members.is_empty());
    Arc::make_mut(&mut browser.profiles).clear();
    observe(&mut state, &browser);
    assert!(state.branches.is_empty());
    assert!(state.known.is_empty());
}

#[test]
fn close_targets_exclude_the_original_and_refuse_changed_pinned_busy_or_edited_members() {
    for mask in 0..32 {
        let (state, mut browser) = setup();
        let mut copy = tab("copy", None);
        if mask & 1 != 0 {
            copy.pin = Some(TabPin::Row)
        }
        if mask & 2 != 0 {
            copy.live.audible = true
        }
        if mask & 4 != 0 {
            copy.live.loading = true
        }
        if mask & 8 != 0 {
            copy.profile_generation += 1
        }
        if mask & 16 != 0 {
            copy.live.navigation = Some(SECOND.into())
        }
        insert(&mut browser, copy);
        let planned = close::targets(&browser, &state.branches[&1]);
        assert_eq!(planned.is_some(), mask == 0);
    }
    let (mut state, browser) = setup();
    let branch = state.branch(&ProfileId::default_profile(), 1).unwrap();
    branch.members.insert(branch.original.clone(), 0);
    assert!(close::targets(&browser, branch).is_none());
    clear(&mut state, |p| p == &ProfileId::default_profile());
    observe(&mut state, &browser);
    assert!(state.branches.is_empty());
    assert!(state.known.is_empty());
}

#[test]
fn bookmark_writes_are_atomic_and_repeat_saves_only_append_new_links() {
    let store = crate::test_fixtures::fresh_store(yukon_state::IdGen::with_launch("branch"));
    let owner = ProfileId::default_profile();
    let mut pages = vec![
        (FIRST.to_owned(), "A".to_owned()),
        ("https://A.example".to_owned(), "A".to_owned()),
    ];
    let (folder, count) = save::write(&store, &owner, None, "Collection", &pages).unwrap();
    assert_eq!(count, 1);
    pages.push((SECOND.to_owned(), "B".to_owned()));
    pages.push(("javascript:alert(1)".to_owned(), "unsafe".to_owned()));
    assert!(save::write(&store, &owner, Some(folder.clone()), "Collection", &pages).is_err());
    assert_eq!(
        store
            .snapshot()
            .bookmarks_of(&owner)
            .unwrap()
            .children(folder.as_str())
            .len(),
        1
    );
    pages.pop();
    for expected in [1, 0] {
        let (saved, added) =
            save::write(&store, &owner, Some(folder.clone()), "Collection", &pages).unwrap();
        assert_eq!(saved, folder);
        assert_eq!(added, expected);
    }
    assert_eq!(
        store
            .snapshot()
            .bookmarks_of(&owner)
            .unwrap()
            .children(folder.as_str())
            .len(),
        2
    );
}

#[test]
fn real_duplicate_and_confirmed_close_keep_original_and_unrelated_tabs() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, mock) = crate::coordinator::tests::plain_app();
    let initial = app.shown_state();
    let window = initial.focus_order.first().unwrap();
    let profile = &initial.window(window.as_str()).unwrap().profile_id;
    let open = |tab| {
        app.dispatch_action(Action::NewTab {
            window: window.clone(),
            tab,
        })
        .unwrap()
        .tab
        .unwrap()
    };
    let source = open(NewTab {
        url: Some(FIRST.into()),
        ..NewTab::default()
    });
    let home = open(NewTab::default());
    let panel = block_on(run(&app, window, profile, Tool::Branch, "", ""));
    let start = panel.rows.iter().find(|row| row.detail == FIRST).unwrap();
    block_on(run(
        &app,
        window,
        profile,
        Tool::Branch,
        &start.buttons[0].action,
        "",
    ));
    let copy = app
        .store()
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    assert_ne!(source, copy);
    let child = open(NewTab {
        url: Some(SECOND.into()),
        opener: Some(copy.clone()),
        ..NewTab::default()
    });
    let kept = open(NewTab {
        url: Some(SECOND.into()),
        opener: Some(copy.clone()),
        ..NewTab::default()
    });
    let unrelated = open(NewTab {
        url: Some(SECOND.into()),
        ..NewTab::default()
    });
    app.dispatch_action(Action::ActivateTab { tab: home.clone() })
        .unwrap();
    block_on(run(
        &app,
        window,
        profile,
        Tool::Branch,
        &format!("keep:1:{kept}"),
        "",
    ));
    for id in [&copy, &child] {
        app.dispatch_action(Action::UpdatePage {
            tab: id.clone(),
            update: PageUpdate {
                loading: Some(false),
                ..PageUpdate::default()
            },
        })
        .unwrap();
    }
    for (allow, edited, navigation) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
        (true, false, false),
    ] {
        mock.set_evaluator(move |_, _| Ok(Some(serde_json::json!(edited))));
        app.hold_confirmations();
        block_on(async {
            let result = run(&app, window, profile, Tool::Branch, "close:1", "");
            futures::pin_mut!(result);
            assert!(futures::poll!(&mut result).is_pending());
            assert_eq!(app.held_confirmations(), 1);
            if navigation {
                app.dispatch_action(Action::UpdatePage {
                    tab: child.clone(),
                    update: PageUpdate {
                        url: Some("https://c.example/".into()),
                        ..PageUpdate::default()
                    },
                })
                .unwrap();
            }
            app.answer_held_confirmations(allow);
            result.await
        });
        let browser = app.store().snapshot();
        for id in [&source, &unrelated, &home, &kept] {
            assert!(browser.tabs.contains_key(id));
        }
        for id in [&copy, &child] {
            assert_eq!(
                browser.tabs.contains_key(id),
                !allow || edited || navigation
            );
        }
    }
    assert!(app.fieldkit.branch.lock().branches.is_empty());
}

#[test]
fn a_tab_in_a_held_window_cannot_join_or_appear_in_a_branch() {
    let (mut state, mut browser) = setup();
    let mut hidden = tab("hidden", Some("copy"));
    hidden.window_id = WindowId::new("held");
    insert(&mut browser, hidden);
    Arc::make_mut(&mut browser.windows).shift_remove(&WindowId::new("held"));
    observe(&mut state, &browser);
    assert!(
        !state.branches[&1]
            .members
            .contains_key(&TabId::new("hidden"))
    );
    assert!(branch_tabs(&browser).all(|t| t.id.as_str() != "hidden"));
}
