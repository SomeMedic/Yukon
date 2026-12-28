use super::*;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::{IdGen, NewTab};

fn store() -> BrowserStore {
    BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 100),
        IdGen::with_launch("timeline"),
    )
}

fn visit(store: &BrowserStore, url: &str) {
    store
        .dispatch(Action::RecordVisit {
            profile: ProfileId::default_profile(),
            url: url.into(),
            title: "Page".into(),
            favicon: None,
        })
        .unwrap();
}

fn window(store: &BrowserStore, url: &str) -> WindowId {
    visit(store, url);
    store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(ProfileId::default_profile()),
            url: Some(url.into()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap()
}

#[test]
fn private_unvisited_and_sensitive_pages_never_enter_a_moment() {
    let store = store();
    let public = window(&store, "https://docs.example/chapter");
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 1);
    for url in [
        "https://private.example/",
        "https://id.example/?access_token=secret",
        "https://id.example/#token",
        "https://id.example/?%63ode=secret",
        "https://id.example/reset-password/secret",
        "https://user:password@example.org/",
    ] {
        visit(&store, url);
        if url.contains("private.example") {
            store
                .dispatch(Action::OpenWindow {
                    kind: WindowKind::Incognito,
                    profile: None,
                    url: Some(url.into()),
                    frame: None,
                })
                .unwrap();
        } else {
            store
                .dispatch(Action::NewTab {
                    window: public.clone(),
                    tab: NewTab {
                        url: Some(url.into()),
                        ..NewTab::default()
                    },
                })
                .unwrap();
        }
        observe_timeline(&mut journal, &store.snapshot(), 2);
    }
    store
        .dispatch(Action::NewTab {
            window: public,
            tab: NewTab {
                url: Some("https://unvisited.example/".into()),
                ..NewTab::default()
            },
        })
        .unwrap();
    observe_timeline(&mut journal, &store.snapshot(), 3);
    assert_eq!(journal.entries.len(), 1);
    let moment = journal.entries.front().unwrap();
    assert_eq!(moment.tab_count(), 1);
    assert_eq!(
        moment.windows[0].1.tabs[0].url,
        "https://docs.example/chapter"
    );
}

#[test]
fn restoring_is_atomic_and_keeps_live_windows_tabs_and_splits() {
    let store = store();
    let profile = ProfileId::default_profile();
    let first = window(&store, "https://books.example/1");
    let a = store
        .snapshot()
        .active_tab(first.as_str())
        .unwrap()
        .id
        .clone();
    let second_url = "https://books.example/2";
    visit(&store, second_url);
    let b = store
        .dispatch(Action::NewTab {
            window: first.clone(),
            tab: NewTab {
                url: Some(second_url.into()),
                ..NewTab::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    store
        .dispatch(Action::SplitTabs {
            tabs: vec![a.clone(), b.clone()],
            orientation: yukon_state::model::Orientation::Horizontal,
        })
        .unwrap();
    store
        .dispatch(Action::ActivateTab { tab: b.clone() })
        .unwrap();
    let second = window(&store, "https://notes.example/");
    store
        .dispatch(Action::FocusWindow {
            window: first.clone(),
        })
        .unwrap();
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 1);
    let moment = journal.entries.front().unwrap();
    assert_eq!(moment.windows.len(), 2);
    assert_eq!(moment.tab_count(), 3);
    store
        .dispatch(Action::CloseWindow { window: second })
        .unwrap();
    let before = store.snapshot();
    let revision = store.current().0;
    restore(&store, &first, &profile, moment).unwrap();
    let after = store.snapshot();
    assert_eq!(store.current().0, revision + 1);
    assert_eq!(after.windows.len(), before.windows.len() + 2);
    assert_eq!(
        after.windows[&first].tab_ids,
        before.windows[&first].tab_ids
    );
    assert!(after.tabs.contains_key(&a) && after.tabs.contains_key(&b));
    let copies: Vec<_> = after
        .windows
        .values()
        .filter(|w| !before.windows.contains_key(&w.id))
        .collect();
    let pair = copies.iter().find(|w| w.tab_ids.len() == 2).unwrap();
    assert_eq!(copies.iter().map(|w| w.tab_ids.len()).sum::<usize>(), 3);
    assert_eq!(after.focus_order.first(), Some(&pair.id));
    assert_eq!(after.active_tab(pair.id.as_str()).unwrap().url, second_url);
    assert!(after.split_of(pair.tab_ids[0].as_str()).is_some());
    assert!(pair.tab_ids.iter().all(|id| !before.tabs.contains_key(id)));
}

#[test]
fn stale_and_foreign_actions_cannot_reopen_a_cleared_page() {
    let store = store();
    let profile = ProfileId::default_profile();
    let url = "https://notes.example/";
    let window = window(&store, url);
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 4);
    let old = journal.entries[0].clone();
    assert!(restore(&store, &window, &ProfileId::new("other"), &old).is_err());
    store
        .dispatch(Action::RemoveHistory {
            profile: profile.clone(),
            url: url.into(),
        })
        .unwrap();
    let revision = store.current().0;
    assert!(restore(&store, &window, &profile, &old).is_err());
    assert_eq!(revision, store.current().0);
    clear(&mut journal, |_| true);
    observe_timeline(&mut journal, &store.snapshot(), 5);
    assert!(journal.entries.is_empty());
    visit(&store, url);
    observe_timeline(&mut journal, &store.snapshot(), 6);
    assert_ne!(journal.entries[0].serial, old.serial);
}

#[test]
fn bounded_journal_keeps_capture_order_even_when_clock_moves_backwards() {
    let store = store();
    let window = window(&store, "https://example.org/");
    let tab = store
        .snapshot()
        .active_tab(window.as_str())
        .unwrap()
        .id
        .clone();
    let mut journal = State::default();
    for n in 0..MAX_MOMENTS + 3 {
        let url = format!("https://example.org/{n}");
        visit(&store, &url);
        store
            .dispatch(Action::UpdatePage {
                tab: tab.clone(),
                update: yukon_state::PageUpdate {
                    url: Some(url),
                    ..yukon_state::PageUpdate::default()
                },
            })
            .unwrap();
        observe_timeline(&mut journal, &store.snapshot(), -(n as i64));
        observe_timeline(&mut journal, &store.snapshot(), -(n as i64));
    }
    assert_eq!(journal.entries.len(), MAX_MOMENTS);
    assert_eq!(journal.entries[0].at, -((MAX_MOMENTS + 2) as i64));
    assert_eq!(journal.entries.back().unwrap().at, -3);
}

#[test]
fn a_bad_second_window_rolls_back_the_first_window_too() {
    let store = store();
    let source = window(&store, "https://first.example/");
    window(&store, "https://second.example/");
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 1);
    let moment = Arc::get_mut(journal.entries.front_mut().unwrap()).unwrap();
    moment.windows[1].1.active = Some(99);
    let before = store.snapshot();
    assert!(restore(&store, &source, &ProfileId::default_profile(), moment).is_err());
    assert!(Arc::ptr_eq(&before, &store.snapshot()));
}

#[test]
fn all_short_visit_and_clear_sequences_respect_the_latest_clear() {
    let store = store();
    let profile = ProfileId::default_profile();
    let url = "https://example.org/";
    window(&store, url);
    for sequence in 0..81 {
        let mut journal = State::default();
        let mut highest_cleared = 0;
        let mut events = sequence;
        let mut visited = true;
        visit(&store, url);
        for step in 0..4 {
            match events % 3 {
                0 => {
                    visit(&store, url);
                    visited = true;
                }
                1 => {
                    store
                        .dispatch(Action::RemoveHistory {
                            profile: profile.clone(),
                            url: url.into(),
                        })
                        .unwrap();
                    clear(&mut journal, |_| true);
                    highest_cleared = journal.serial;
                    visited = false;
                }
                _ => {}
            }
            observe_timeline(&mut journal, &store.snapshot(), step);
            assert_eq!(!journal.entries.is_empty(), visited);
            assert!(journal.entries.iter().all(|m| m.serial > highest_cleared));
            events /= 3;
        }
    }
}

#[test]
fn two_regular_profiles_never_share_a_moment_or_a_restore_target() {
    let store = store();
    let personal = ProfileId::default_profile();
    let source = window(&store, "https://personal.example/");
    let other = store
        .dispatch(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        })
        .unwrap()
        .profile
        .unwrap();
    let url = "https://work.example/";
    store
        .dispatch(Action::RecordVisit {
            profile: other.clone(),
            url: url.into(),
            title: "Work".into(),
            favicon: None,
        })
        .unwrap();
    let other_window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(other.clone()),
            url: Some(url.into()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 1);
    assert_eq!(journal.entries.len(), 2);
    let own = journal
        .entries
        .iter()
        .find(|m| m.profile == personal)
        .unwrap();
    let work = journal.entries.iter().find(|m| m.profile == other).unwrap();
    assert_eq!(own.tab_count(), 1);
    assert_eq!(work.tab_count(), 1);
    assert_eq!(work.windows[0].1.tabs[0].url, url);
    assert!(restore(&store, &source, &other, work).is_err());
    assert!(restore(&store, &other_window, &personal, own).is_err());
    assert!(!work.available(&store.snapshot(), &personal));
}

#[test]
fn preview_steps_between_exact_moments_and_marks_the_active_page() {
    let store = store();
    let source = window(&store, "https://journal.example/first");
    let mut journal = State::default();
    observe_timeline(&mut journal, &store.snapshot(), 7);
    for url in [
        "https://journal.example/second",
        "https://journal.example/third",
    ] {
        visit(&store, url);
        store
            .dispatch(Action::NewTab {
                window: source.clone(),
                tab: NewTab {
                    url: Some(url.into()),
                    ..NewTab::default()
                },
            })
            .unwrap();
        observe_timeline(&mut journal, &store.snapshot(), 7);
    }
    let panel = preview(journal.entries.make_contiguous(), 1, &store.snapshot());
    let actions: Vec<_> = panel.rows[0]
        .buttons
        .iter()
        .map(|button| button.action.as_str())
        .collect();
    assert_eq!(actions, ["restore:2", "view:1", "view:3"]);
    let active = panel
        .rows
        .iter()
        .find(|row| row.depth == 1 && row.title.starts_with('●'))
        .unwrap();
    assert_eq!(active.detail, "https://journal.example/second");
    assert!(!panel.rows.iter().any(|row| row.detail.contains("third")));
}
