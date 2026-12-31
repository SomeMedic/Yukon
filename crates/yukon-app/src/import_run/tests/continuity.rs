use super::*;

fn entry(url: &str, window_index: usize, active: bool) -> ImportedTab {
    ImportedTab {
        url: url.into(),
        window_index,
        active,
        ..ImportedTab::default()
    }
}

fn send(app: &AppCoordinator, tabs: Vec<ImportedTab>) -> u64 {
    apply(
        app,
        chrome_plan(&["tabs"]),
        vec![ReadProfile {
            tabs: Some(Ok(tabs)),
            ..ReadProfile::default()
        }],
    )
}

#[test]
fn one_window_preserves_intentional_duplicates_but_retry_adds_nothing() {
    let app = coordinator(|_| {});
    let tabs = vec![
        entry("https://work.example/view", 0, false),
        entry("https://work.example/view", 0, true),
        entry("https://work.example/view#notes", 0, false),
    ];
    for expected in [3, 0] {
        send(&app, tabs.clone());
        assert_eq!(
            app.import_progress().unwrap().stage("tabs").unwrap().done,
            expected
        );
        let state = app.store().snapshot();
        let window = &state.windows[&state.window_order[0]];
        assert_eq!(window.tab_ids.len(), 4);
        assert!(state.tabs[window.active_tab().unwrap()].url.is_empty());
    }
}

#[test]
fn repeated_import_appends_a_new_tab_to_its_matching_second_window() {
    let app = coordinator(|_| {});
    let mut tabs = vec![
        entry("https://left.example/", 0, true),
        entry("https://right.example/", 1, true),
    ];
    send(&app, tabs.clone());
    let owner = app.store().snapshot().window_order[1].clone();
    tabs.push(entry("https://right.example/extra", 1, false));
    send(&app, tabs);
    let state = app.store().snapshot();
    assert_eq!(state.window_order.len(), 2);
    assert_eq!(state.windows[&owner].tab_ids.len(), 2);
    assert_eq!(
        state.tabs[&state.windows[&owner].tab_ids[1]].url,
        "https://right.example/extra"
    );
}

#[test]
fn public_sessions_exclude_local_and_non_web_entries() {
    let app = coordinator(|_| {});
    send(
        &app,
        vec![
            entry("https://user@example.test/", 0, true),
            entry("file:///local", 1, false),
            entry("chrome://newtab/", 1, false),
            entry("https://", 1, false),
            entry("https://ordinary.example/path?q=1#notes", 2, false),
        ],
    );
    let state = app.store().snapshot();
    assert_eq!(state.window_order.len(), 1);
    assert_eq!(
        app.import_progress().unwrap().stage("tabs").unwrap().done,
        1
    );
}

#[test]
fn firefox_group_and_window_layout_survive_a_second_import() {
    let app = coordinator(|_| {});
    let mut plan = chrome_plan(&["tabs"]);
    plan.source_id = "firefox".into();
    plan.source_name = "Firefox".into();
    for added in [2, 0] {
        let mut tab = entry("https://group.example/", 0, true);
        tab.group_id = Some("work".into());
        apply(
            &app,
            plan.clone(),
            vec![ReadProfile {
                tabs: Some(Ok(vec![tab, entry("https://later.example/", 1, true)])),
                tab_groups: vec![ImportedTabGroup {
                    id: "work".into(),
                    title: "Projects".into(),
                    color: "orange".into(),
                    collapsed: true,
                }],
                ..ReadProfile::default()
            }],
        );
        let state = app.store().snapshot();
        assert_eq!(state.window_order.len(), 2);
        let group = state.groups.values().next().unwrap();
        assert_eq!(group.name, "Projects");
        assert!(group.collapsed);
        assert_eq!(group.tab_ids.len(), 1);
        assert_eq!(
            app.import_progress().unwrap().stage("tabs").unwrap().done,
            added
        );
    }
}

#[test]
fn resume_requires_current_run_and_selects_exact_duplicate_without_reopening_it() {
    let app = coordinator(|_| {});
    let tabs = vec![
        entry("https://work.example/view", 0, false),
        entry("https://work.example/view", 0, true),
    ];
    let run = send(&app, tabs.clone());
    let first = app.import_progress().unwrap().session;
    let desired = first.resume.as_ref().unwrap();
    assert_eq!(first.windows, 1);
    assert_eq!(
        desired.tab,
        app.store().snapshot().windows[&desired.window].tab_ids[2]
    );
    let again = send(&app, tabs);
    let second = app.import_progress().unwrap().session;
    assert_eq!(second.reused, 2);
    assert_eq!(second.resume, first.resume);
    assert!(!app.resume_imported_session(run));
    assert!(app.resume_imported_session(again));
    assert_eq!(
        app.store().snapshot().windows[&desired.window].active_tab(),
        Some(&desired.tab)
    );
    app.dispatch_quietly(yukon_state::Action::ForgetTabs {
        tabs: vec![desired.tab.clone()],
    });
    assert!(!app.resume_imported_session(again));
}

#[test]
fn resume_prefers_most_recent_selected_tab_over_an_inactive_one() {
    let app = coordinator(|_| {});
    let mut tabs = vec![
        entry("https://a.example/", 0, true),
        entry("https://b.example/", 1, true),
        entry("https://c.example/", 1, false),
    ];
    for (index, tab) in tabs.iter_mut().enumerate() {
        tab.last_active = Some(index as f64);
    }
    let run = send(&app, tabs);
    let session = app.import_progress().unwrap().session;
    assert_eq!(session.windows, 2);
    assert!(app.resume_imported_session(run));
    let state = app.store().snapshot();
    assert_eq!(state.focus_order[0], state.window_order[1]);
    assert_eq!(
        state.active_tab(state.focus_order[0].as_str()).unwrap().url,
        "https://b.example/"
    );
}

#[test]
fn the_profile_finishes_writing_before_the_first_imported_tab_opens() {
    let owner = Arc::new(std::sync::OnceLock::<std::sync::Weak<AppCoordinator>>::new());
    let observer = owner.clone();
    let seen = Arc::new(AtomicBool::new(false));
    let checked = seen.clone();
    let app = coordinator(|engine| {
        engine.set_service_handler("ac_history_import", move |_, _| {
            let app = observer.get().unwrap().upgrade().unwrap();
            let state = app.store().snapshot();
            assert!(
                state
                    .tabs
                    .values()
                    .all(|tab| tab.url != "https://later.example/")
            );
            assert_ne!(
                app.import_progress().unwrap().stage("tabs").unwrap().state,
                StageState::Done
            );
            checked.store(true, Ordering::SeqCst);
            Ok(json!({ "ok": true }))
        });
    });
    owner.set(Arc::downgrade(&app)).unwrap();
    let mut read = history_read(1);
    read[0].tabs = Some(Ok(vec![entry("https://later.example/", 0, true)]));
    apply(&app, chrome_plan(&["tabs", "history"]), read);
    assert!(seen.load(Ordering::SeqCst));
    let finished = app.import_progress().unwrap();
    assert_eq!(finished.stage("tabs").unwrap().done, 1);
    assert_eq!(finished.session.windows, 1);
}

#[test]
fn every_selected_occurrence_survives_partial_overlap_and_retry() {
    for count in 1..=4 {
        for already in 0..=count {
            for active in 0..count {
                let app = coordinator(|_| {});
                let tabs: Vec<_> = (0..count)
                    .map(|index| entry("https://work.example/view", 0, index == active))
                    .collect();
                if already != 0 {
                    send(&app, tabs[..already].to_vec());
                }
                for reused in [already, count] {
                    let run = send(&app, tabs.clone());
                    let progress = app.import_progress().unwrap();
                    assert_eq!(progress.session.reused, reused);
                    assert_eq!(progress.stage("tabs").unwrap().done, count - reused);
                    assert!(app.resume_imported_session(run));
                    let state = app.store().snapshot();
                    let window = &state.windows[&state.window_order[0]];
                    assert_eq!(window.tab_ids.len(), count + 1);
                    assert_eq!(window.active_tab(), Some(&window.tab_ids[active + 1]));
                }
            }
        }
    }
}

#[test]
fn an_open_security_warning_is_neither_duplicated_nor_activated() {
    let app = coordinator(|_| {});
    let tabs = vec![entry("https://offline.example/", 0, true)];
    let run = send(&app, tabs.clone());
    let target = app.import_progress().unwrap().session.resume.unwrap();
    let mut next = (*app.store().snapshot()).clone();
    let page = Arc::make_mut(Arc::make_mut(&mut next.tabs).get_mut(&target.tab).unwrap());
    page.live.security = yukon_state::tabs::SecurityState::Dangerous;
    app.store().replace(next);
    assert!(!app.resume_imported_session(run));
    let again = send(&app, tabs);
    let imported = app.import_progress().unwrap();
    assert_eq!(imported.stage("tabs").unwrap().done, 0);
    assert_eq!(imported.session.reused, 1);
    assert!(imported.session.resume.is_none());
    assert!(!app.resume_imported_session(again));
    let state = app.store().snapshot();
    assert_eq!(state.windows[&target.window].tab_ids.len(), 2);
    assert_ne!(
        state.windows[&target.window].active_tab(),
        Some(&target.tab)
    );
}
