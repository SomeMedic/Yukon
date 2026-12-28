use super::*;
use std::sync::Arc;
use yukon_state::profiles::Profile;

const A: &str = "https://a.example/";
const B: &str = "https://b.example/";
const C: &str = "https://c.example/";
const D: &str = "https://d.example/";

fn tab(id: &str, url: &str, at: i64) -> Tab {
    Tab::new(
        TabId::new(id),
        WindowId::new("window"),
        ProfileId::default_profile(),
        url,
        at,
    )
}

fn show(state: &mut State, browser: &mut BrowserState, tab: &Tab, at: i64, record: bool) {
    if !tab.is_incognito() {
        let profile = tab.profile_id.clone();
        Arc::make_mut(&mut browser.profiles)
            .entry(profile.clone())
            .or_insert_with(|| {
                Arc::new(Profile {
                    id: profile,
                    ..Profile::default_profile()
                })
            });
    }
    Arc::make_mut(&mut browser.tabs).insert(tab.id.clone(), Arc::new(tab.clone()));
    if record {
        let engine = browser.engine_profile(&tab.profile_id);
        let history = Arc::make_mut(&mut browser.history)
            .entry(engine)
            .or_default();
        Arc::make_mut(history).record_visit(&tab.url, &tab.title, None, at);
    }
    observe_trail(state, browser, at);
}

#[test]
fn delayed_child_keeps_the_page_that_opened_it_and_its_own_tab_lineage() {
    let mut state = State::default();
    let mut browser = BrowserState::default();
    let mut source = tab("one", A, 1);
    show(&mut state, &mut browser, &source, 1, true);
    let mut child = tab("two", C, 2);
    child.link_opener_id = Some(source.id.clone());
    child.live.loading = true;
    show(&mut state, &mut browser, &child, 2, false);
    source.url = B.into();
    show(&mut state, &mut browser, &source, 3, true);
    child.live.loading = false;
    show(&mut state, &mut browser, &child, 4, true);
    child.url = D.into();
    show(&mut state, &mut browser, &child, 5, true);
    child.title = "  Updated\npage".into();
    show(&mut state, &mut browser, &child, 6, false);
    assert_eq!(state.visits.len(), 4);
    assert_eq!(state.visits[&2].parent, Some(1));
    assert_eq!(state.visits[&3].parent, Some(1));
    assert_eq!(state.visits[&4].parent, Some(3));
    let tree = state.panel(&source.profile_id, None);
    assert_eq!(
        tree.rows.iter().map(|r| r.depth).collect::<Vec<_>>(),
        [0, 1, 2, 1]
    );
    assert!(tree.rows[1].title.starts_with("├─"));
    assert!(tree.rows[3].title.starts_with("└─"));
    assert!(tree.rows[1].detail.contains("a.example"));
    assert!(tree.rows[2].detail.contains("c.example"));
    assert!(!tree.rows[2].title.contains('\n'));
    let route = state.panel(&child.profile_id, Some(4));
    assert_eq!(route.rows.len(), 3);
    assert_eq!(route.rows[0].detail, A);
    assert!(route.rows[1].detail.contains(C));
    assert!(route.rows[2].detail.contains(D));
    assert_eq!(route.rows[0].buttons.last().unwrap().action, "");
}

#[test]
fn speculative_private_and_cross_profile_pages_do_not_create_edges() {
    let mut state = State::default();
    let mut browser = BrowserState::default();
    let mut source = tab("one", A, 1);
    show(&mut state, &mut browser, &source, 1, false);
    assert!(state.visits.is_empty());
    source.live.navigation = Some(A.into());
    show(&mut state, &mut browser, &source, 2, true);
    assert!(state.visits.is_empty());
    source.live.navigation = None;
    show(&mut state, &mut browser, &source, 3, false);
    let mut child = tab("two", B, 4);
    child.link_opener_id = Some(source.id.clone());
    child.profile_id = ProfileId::incognito(&child.window_id, &source.profile_id);
    show(&mut state, &mut browser, &child, 4, true);
    assert_eq!(state.tabs.len(), 1);
    assert_eq!(state.visits.len(), 1);
    child.profile_id = ProfileId::new("other");
    show(&mut state, &mut browser, &child, 5, true);
    assert_eq!(state.visits[&2].parent, None);
    assert!(state.visit(&child.profile_id, 1).is_none());
    assert!(state.panel(&source.profile_id, Some(2)).rows.is_empty());
    assert_eq!(state.panel(&source.profile_id, None).rows.len(), 1);
    source.url = "https://user:pass@example.com/".into();
    show(&mut state, &mut browser, &source, 6, true);
    source.url = C.into();
    show(&mut state, &mut browser, &source, 7, true);
    assert_eq!(state.visits.len(), 3);
    assert_eq!(state.visits[&3].parent, None);
}

#[test]
fn clearing_history_drops_even_pending_origins_and_invalidates_old_actions() {
    let mut state = State::default();
    let mut browser = BrowserState::default();
    let source = tab("one", A, 1);
    show(&mut state, &mut browser, &source, 1, true);
    let mut child = tab("two", B, 2);
    child.link_opener_id = Some(source.id.clone());
    show(&mut state, &mut browser, &child, 2, false);
    Arc::make_mut(&mut browser.history).clear();
    clear(&mut state, |_| true);
    observe_trail(&mut state, &browser, 3);
    assert!(state.visits.is_empty());
    show(&mut state, &mut browser, &child, 4, true);
    assert!(state.visit(&source.profile_id, 1).is_none());
    assert_eq!(state.visits.len(), 1);
    assert_eq!(state.visits[&2].parent, None);
}

#[test]
fn evicted_visits_do_not_reappear_from_unchanged_open_tabs() {
    let mut state = State::default();
    let mut browser = BrowserState::default();
    let source = tab("one", A, 1);
    show(&mut state, &mut browser, &source, 1, true);
    let mut child = tab("two", B, 2);
    child.link_opener_id = Some(source.id.clone());
    for at in 2..=MAX_VISITS as i64 + 2 {
        child.url = format!("https://b.example/{at}");
        show(&mut state, &mut browser, &child, at, true);
    }
    let next = state.next;
    observe_trail(&mut state, &browser, next as i64 + 1);
    assert_eq!(state.next, MAX_VISITS as u64 + 2);
    assert_eq!(state.visits.len(), MAX_VISITS);
    let tree = state.panel(&source.profile_id, None);
    assert_eq!(tree.rows.len(), MAX_VISITS);
    assert_eq!(tree.rows.first().unwrap().depth, 0);
    assert_eq!(tree.rows.last().unwrap().depth, MAX_VISITS - 1);
}

#[test]
fn all_short_interleavings_keep_only_older_same_profile_ancestors() {
    for mut choices in 0..5_usize.pow(5) {
        let mut state = State::default();
        let mut browser = BrowserState::default();
        let mut source = tab("one", A, 1);
        let mut child = tab("two", B, 1);
        child.link_opener_id = Some(source.id.clone());
        for at in 1..=5 {
            match choices % 5 {
                0 | 1 => {
                    source.url = if choices % 5 == 0 { A } else { C }.into();
                    show(&mut state, &mut browser, &source, at, true);
                }
                2 | 3 => {
                    child.url = if choices % 5 == 2 { B } else { D }.into();
                    show(&mut state, &mut browser, &child, at, true);
                }
                _ => {
                    Arc::make_mut(&mut browser.history).clear();
                    clear(&mut state, |_| true);
                }
            }
            for (id, visit) in &state.visits {
                if let Some(parent) = visit.parent {
                    assert!(parent < *id);
                    assert_eq!(state.visits[&parent].profile, visit.profile);
                }
            }
            choices /= 5;
        }
    }
}

#[test]
fn an_unconfirmed_opener_does_not_pass_off_its_previous_page_as_the_source() {
    let mut state = State::default();
    let mut browser = BrowserState::default();
    let mut source = tab("one", A, 1);
    show(&mut state, &mut browser, &source, 1, true);
    source.url = B.into();
    show(&mut state, &mut browser, &source, 2, false);
    let mut child = tab("two", C, 3);
    child.link_opener_id = Some(source.id);
    show(&mut state, &mut browser, &child, 3, true);
    assert_eq!(state.visits[&2].parent, None);
}

#[test]
fn real_tab_actions_wait_for_history_and_loading_before_creating_a_branch() {
    use yukon_state::persistence::session::SessionData;
    use yukon_state::{BrowserStore, IdGen, PageUpdate};
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(Default::default()), 0),
        IdGen::with_launch("trail"),
    );
    let window = store
        .dispatch_at(
            Action::OpenWindow {
                kind: yukon_state::windows::WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            },
            0,
        )
        .unwrap()
        .window
        .unwrap();
    let profile = ProfileId::default_profile();
    let mut state = State::default();
    let mut dispatch = |action, at| {
        let result = store.dispatch_at(action, at).unwrap();
        observe_trail(&mut state, &store.snapshot(), at);
        result.tab
    };
    let new_tab = |url: &str, opener| Action::NewTab {
        window: window.clone(),
        tab: NewTab {
            url: Some(url.into()),
            opener,
            ..NewTab::default()
        },
    };
    let record = |url: &str| Action::RecordVisit {
        profile: profile.clone(),
        url: url.into(),
        title: "Page".into(),
        favicon: None,
    };
    let loading = |id: &TabId, loading| Action::UpdatePage {
        tab: id.clone(),
        update: PageUpdate {
            loading: Some(loading),
            ..PageUpdate::default()
        },
    };
    let source = dispatch(new_tab(A, None), 1).unwrap();
    dispatch(record(A), 2);
    let child = dispatch(new_tab(B, Some(source)), 3).unwrap();
    dispatch(loading(&child, true), 4);
    dispatch(record(B), 5);
    assert_eq!(state.visits.len(), 1);
    store.dispatch_at(loading(&child, false), 6).unwrap();
    observe_trail(&mut state, &store.snapshot(), 6);
    assert_eq!(state.visits.len(), 2);
    assert_eq!(state.visits[&2].parent, Some(1));
}
