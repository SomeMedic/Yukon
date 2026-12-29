use super::*;
use gpui::point;

#[test]
fn turns_wrap_in_both_directions_and_recover_after_removal() {
    for n in 2..=128 {
        for index in 0..n {
            let mut c = Cursor { index, travel: 0. };
            c.turn(n, true);
            assert_eq!(c.index, (index + 1) % n);
            c.turn(n, false);
            assert_eq!(c.index, index);
            c.turn(n + 1, true);
            assert_eq!(c.index, index + 1);
            c.turn(n, false);
            assert!(c.index < n);
        }
    }
}

#[test]
fn a_notch_moves_one_card_and_inertia_does_not_keep_turning() {
    let mut c = Cursor::default();
    let mut ev = ScrollEvent {
        delta: ScrollDelta::Lines(point(0., -3.)),
        ..Default::default()
    };
    assert!(!c.scroll(1, &ev));
    assert!(c.scroll(3, &ev));
    assert_eq!(c.index, 1);
    ev.momentum_phase = ScrollPhase::Changed;
    assert!(!c.scroll(3, &ev));
    ev.momentum_phase = ScrollPhase::None;
    ev.delta = ScrollDelta::Pixels(point(px(tools::TURN_DISTANCE * 0.6), px(1.)));
    assert!(!c.scroll(3, &ev));
    assert!(c.scroll(3, &ev));
    assert_eq!(c.index, 0);
}
