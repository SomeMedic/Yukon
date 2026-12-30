use super::*;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::{Action, BrowserStore, IdGen, NewTab, TabId};

fn show(state: &mut State, profile: &ProfileId) -> u64 {
    let panel = state.home(profile, "").0;
    let action = &panel.rows[0].buttons[0].action;
    assert!(state.home(profile, action).1);
    state.shelves[profile].session
}

fn text() -> ShelfValue {
    ShelfValue::Text("notes".into())
}

#[test]
fn only_live_web_tabs_in_the_right_regular_profile_can_see_the_shelf() {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("shelf"),
    );
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: Some("https://example.test/".into()),
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let state = store.snapshot();
    let tab = state.active_tab(window.as_str()).unwrap();
    let origin = Origin {
        window: window.clone(),
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    };
    assert!(available(&state, &origin));
    assert!(!available(
        &state,
        &Origin {
            profile: ProfileId::new("other"),
            ..origin.clone()
        }
    ));
    assert!(!available(
        &state,
        &Origin {
            tab: TabId::new("other"),
            ..origin.clone()
        }
    ));
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab::default(),
        })
        .unwrap();
    let state = store.snapshot();
    assert!(!available(&state, &origin));
    assert!(!available(
        &state,
        &Origin {
            tab: state.active_tab(window.as_str()).unwrap().id.clone(),
            ..origin
        }
    ));
}

#[test]
fn over_budget_batches_and_unsafe_links_leave_existing_items_untouched() {
    let mut state = State::default();
    let p = ProfileId::default_profile();
    let s = show(&mut state, &p);
    for value in [
        ShelfValue::Link("file:///tmp/private.txt".into()),
        ShelfValue::Link("javascript:alert(1)".into()),
        ShelfValue::Link("https://name:password@example.org/".into()),
        ShelfValue::Image(Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            b"wrong".to_vec(),
        ))),
        ShelfValue::Text(" ".into()),
        ShelfValue::Text("bad\0text".into()),
        ShelfValue::Text("a".repeat(ShelfSnapshot::TEXT_BYTES + 1)),
    ] {
        state.apply(&p, ShelfAction::Add(s, vec![text(), value]));
        assert!(state.shelves[&p].items.is_empty());
        assert!(state.shelves[&p].message.is_some());
    }
    state.apply(
        &p,
        ShelfAction::Add(s, (0..ShelfSnapshot::LIMIT).map(|_| text()).collect()),
    );
    let first = state.shelves[&p].items[0].0;
    state.apply(&p, ShelfAction::Add(s, vec![text()]));
    assert_eq!(state.shelves[&p].items.len(), ShelfSnapshot::LIMIT);
    assert_eq!(state.shelves[&p].items[0].0, first);
}

#[test]
fn bytes_are_bounded_per_profile_and_reclaimed_by_removal() {
    let p = ProfileId::default_profile();
    let mut state = State::default();
    let s = show(&mut state, &p);
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.resize(ShelfSnapshot::IMAGE_BYTES, 0);
    let picture = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, data));
    let count = TOTAL_BYTES / ShelfSnapshot::IMAGE_BYTES;
    let photos = (0..count)
        .map(|_| ShelfValue::Image(Arc::clone(&picture)))
        .collect();
    state.apply(&p, ShelfAction::Add(s, photos));
    assert_eq!(state.shelves[&p].items.len(), count);
    state.apply(&p, ShelfAction::Add(s, vec![text()]));
    assert_eq!(state.shelves[&p].items.len(), count);
    assert!(state.shelves[&p].message.is_some());
    let id = state.shelves[&p].items[0].0;
    state.apply(&p, ShelfAction::Remove(s, id));
    state.apply(&p, ShelfAction::Add(s, vec![text()]));
    assert!(state.shelves[&p].message.is_none());
    assert_eq!(state.shelves[&p].items.len(), count);
}

#[test]
fn profile_removal_and_history_clears_drop_tokens_alongside_contents() {
    let mut state = State::default();
    let a = ProfileId::default_profile();
    let b = ProfileId::new("other");
    let sa = show(&mut state, &a);
    let sb = show(&mut state, &b);
    assert!(!state.apply(&b, ShelfAction::Add(sa, vec![text()])));
    state.apply(&a, ShelfAction::Add(sa, vec![text()]));
    state.apply(&b, ShelfAction::Add(sb, vec![text()]));
    clear(&mut state, |p| p == &a);
    assert!(!state.shelves.contains_key(&a));
    let next = show(&mut state, &a);
    assert_ne!(sa, next);
    assert!(!state.apply(&a, ShelfAction::Add(sa, vec![text()])));
    assert!(state.shelves[&a].items.is_empty());
    assert_eq!(state.shelves[&b].items.len(), 1);
}

#[test]
fn all_short_edit_sequences_preserve_contents_on_hide_and_reject_late_drops() {
    let p = ProfileId::default_profile();
    for mut sequence in 0..5_u32.pow(5) {
        let mut state = State::default();
        let mut session = show(&mut state, &p);
        let mut count = 0usize;
        for _ in 0..5 {
            match sequence % 5 {
                0 => {
                    state.apply(&p, ShelfAction::Add(session, vec![text()]));
                    count += 1;
                }
                1 => {
                    let id = state.shelves[&p].items.first().map_or(0, |item| item.0);
                    state.apply(&p, ShelfAction::Remove(session, id));
                    count = count.saturating_sub(1);
                }
                2 | 3 => {
                    if sequence % 5 == 2 {
                        state.apply(&p, ShelfAction::Clear(session));
                        count = 0;
                    } else {
                        state.apply(&p, ShelfAction::Hide(session));
                        assert!(!state.apply(&p, ShelfAction::Add(session, vec![text()])));
                        show(&mut state, &p);
                    }
                    assert!(!state.apply(&p, ShelfAction::Add(session, vec![text()])));
                    session = state.shelves[&p].session;
                }
                _ => {
                    state.apply(&p, ShelfAction::Fold(session));
                }
            }
            sequence /= 5;
            assert_eq!(state.shelves[&p].items.len(), count);
        }
    }
}
