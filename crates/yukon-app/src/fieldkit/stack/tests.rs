use super::*;

fn tab(index: usize) -> Tab {
    Tab::new(
        TabId::new(format!("tab:{index}")),
        WindowId::new("here"),
        ProfileId::default_profile(),
        format!("https://example.org/{index}"),
        0,
    )
}

#[test]
fn every_stack_command_sequence_keeps_an_ordered_set_without_closing_any_tab() {
    let tabs = [tab(0), tab(1), tab(2)];
    let candidates = tabs.iter().collect::<Vec<_>>();
    for mut sequence in 0..6_u32.pow(5) {
        let mut deck = Vec::new();
        let mut expected = Vec::new();
        for _ in 0..5 {
            let op = sequence % 6;
            sequence /= 6;
            let action = match op {
                0..=2 => {
                    let i = op as usize;
                    if !expected.contains(&i) {
                        expected.push(i)
                    }
                    format!("add:0:{}", token(&tabs[i]))
                }
                3 => {
                    expected.retain(|i| *i != 0);
                    format!("remove:0:{}", token(&tabs[0]))
                }
                4 => {
                    expected.clear();
                    "clear:0".into()
                }
                _ => {
                    for i in 0..3 {
                        if !expected.contains(&i) {
                            expected.push(i)
                        }
                    }
                    "all:0".into()
                }
            };
            let (panel, activate) = edit(&mut deck, &candidates, &action);
            assert!(activate.is_none());
            assert_eq!(panel.cards.len(), expected.len());
            assert!(
                deck.iter().eq(expected
                    .iter()
                    .map(|&i| key(&tabs[i]))
                    .collect::<Vec<_>>()
                    .iter())
            );
        }
    }
}

#[test]
fn only_current_cards_in_their_original_scope_can_be_activated() {
    let first = tab(1);
    let mut second = tab(2);
    let mut deck = Vec::new();
    let cards = edit(&mut deck, &[&first, &second], "all:0").0.cards;
    let show = &cards[1].action;
    assert_eq!(
        edit(&mut deck, &[&first, &second], show).1,
        Some(second.id.clone())
    );
    second.profile_generation += 1;
    assert!(edit(&mut deck, &[&first, &second], show).1.is_none());
    assert_eq!(deck.len(), 1);
    assert!(edit(&mut deck, &[], &cards[0].action).1.is_none());
    assert!(deck.is_empty());
}

#[test]
fn stack_excludes_temporary_foreign_and_non_web_tabs() {
    let mut sample = tab(0);
    let w = sample.window_id.clone();
    let p = sample.profile_id.clone();
    assert!(available(&sample, &w, &p));
    assert!(!available(&sample, &WindowId::new("away"), &p));
    assert!(!available(&sample, &w, &ProfileId::new("other")));
    sample.live.peek = true;
    assert!(!available(&sample, &w, &p));
    sample.live.peek = false;
    sample.live.ghost_url = Some("https://example.org".into());
    assert!(!available(&sample, &w, &p));
    sample.live.ghost_url = None;
    sample.url = "yukon://settings".into();
    assert!(!available(&sample, &w, &p));
}

#[test]
fn cards_are_bounded_and_extra_sources_can_be_selected_after_a_removal() {
    let tabs = (0..LIMIT + 1).map(tab).collect::<Vec<_>>();
    let items = tabs.iter().collect::<Vec<_>>();
    let mut deck = Vec::new();
    let (panel, _) = edit(&mut deck, &items, "all:0");
    assert_eq!(panel.cards.len(), LIMIT);
    assert_eq!(panel.rows.len(), PAGE + 1);
    edit(&mut deck, &items, &panel.cards[0].remove);
    let (last, _) = edit(&mut deck, &items, "page:120");
    let add = &last.rows.last().unwrap().buttons[0].action;
    edit(&mut deck, &items, add);
    assert_eq!(deck.last().unwrap().0, tabs[LIMIT].id);
}
