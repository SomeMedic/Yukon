use super::*;
use crate::sidebar::theme_rails::Page;

const WIDTH: f32 = 1512.;

fn fit(page: Page, count: usize) -> Shelf {
    Shelf::fit(WIDTH, false, page, count)
}

fn check_frame(frame: &Frame) {
    let shelf = frame.shelf;
    assert!((shelf.left * 2. + shelf.width - WIDTH).abs() < 0.01);
    let mut right = 0.;
    for slot in &frame.slots {
        assert!(slot.width >= 0. && slot.left >= right - 0.01);
        assert!((0.0..=1.0).contains(&slot.opacity));
        right = slot.left + slot.width;
    }
    assert!(right <= shelf.visible + 0.01);
    let marker = frame.marker.unwrap();
    assert!(marker.left >= 0. && marker.left + marker.width <= shelf.visible + 0.01);
}

#[test]
fn canoe_retargets_marker_and_hit_boxes_from_the_displayed_frame() {
    let start = motion_clock::now();
    let ids = ["a", "b", "c"].map(TabId::new);
    let home = fit(Page::Home, ids.len());
    let web = fit(Page::Web, ids.len());
    let mut motion = Motion::new(home, Some(0), &ids);
    motion.update(web, Some(2), &ids, false, start);
    let middle = start + duration::slow() / 2;
    assert!(motion.progress.running(start + duration::base()));
    let before = motion.frame(middle);
    check_frame(&before);
    let marker = before.marker.unwrap();
    assert!(marker.left > 0. && marker.left < (home.inactive + home.spacing) * 2.);
    assert!(marker.width > home.address && marker.width < web.address);
    assert!(before.reload > 0. && before.reload < web.controls);
    motion.update(home, Some(1), &ids, false, middle);
    let after = motion.frame(middle);
    assert_eq!(before.marker, after.marker);
    assert_eq!(before.slots, after.slots);
    assert_eq!(before.shelf.width, after.shelf.width);
    let end = middle + duration::slow();
    motion.update(home, Some(1), &ids, false, end);
    assert!(!motion.progress.running(end));
    assert_eq!(
        motion.frame(end).marker.unwrap().left,
        home.inactive + home.spacing
    );
}

#[test]
fn canoe_insert_and_close_keep_surviving_icons_in_order_without_ghost_targets() {
    let start = motion_clock::now();
    let old = ["a", "c"].map(TabId::new);
    let added = ["a", "b", "c"].map(TabId::new);
    let mut motion = Motion::new(fit(Page::Home, 2), Some(0), &old);
    motion.update(fit(Page::Web, 3), Some(1), &added, false, start);
    let entering = motion.frame(start);
    assert_eq!(entering.slots[1].width, 0.);
    assert_eq!(entering.slots[1].opacity, 0.);
    for i in 0..6 {
        check_frame(&motion.frame(start + duration::slow() * i / 10));
    }
    let close = start + duration::slow() / 2;
    let prior = motion.frame(close);
    motion.update(fit(Page::Home, 2), Some(1), &old, false, close);
    let exiting = motion.frame(close);
    assert_eq!(exiting.slots, [prior.slots[0], prior.slots[2]]);
    for i in 0..=10 {
        check_frame(&motion.frame(close + duration::slow() * i / 10));
    }
    assert!(!motion.progress.running(close + duration::slow()));
}

#[test]
fn canoe_reduced_motion_drag_resize_and_reorder_settle_immediately() {
    let now = motion_clock::now();
    let ids = ["a", "b"].map(TabId::new);
    let shelf = fit(Page::Home, 2);
    let mut motion = Motion::new(shelf, Some(0), &ids);
    motion.update(shelf, Some(1), &ids, false, now);
    assert!(motion.progress.running(now));
    motion.update(shelf, Some(1), &ids, true, now);
    assert!(!motion.progress.running(now));
    motion.update(shelf, Some(0), &["b", "a"].map(TabId::new), false, now);
    assert!(!motion.progress.running(now));
    motion.update(
        Shelf::fit(900., false, Page::Home, 2),
        Some(1),
        &ids,
        false,
        now,
    );
    assert!(!motion.progress.running(now));
}

#[test]
fn canoe_overflow_preserves_scroll_targets_and_only_tracks_the_active_tab() {
    let now = motion_clock::now();
    let tabs: Vec<_> = (0..100).map(|i| TabId::new(i.to_string())).collect();
    let shelf = fit(Page::Home, tabs.len());
    let mut motion = Motion::new(shelf, Some(0), &tabs);
    motion.update(shelf, Some(99), &tabs, false, now);
    assert_eq!(motion.layout.tabs, tabs[99..]);
    let middle = motion.frame(now + duration::base() / 2);
    assert!(middle.slots.is_empty());
    let marker = middle.marker.unwrap();
    assert!(marker.opacity > 0. && marker.opacity < 1.);
    assert_eq!(marker.width, shelf.address);
    assert_eq!(marker.left, 99. * (shelf.spacing + shelf.inactive));
    assert!(!motion.progress.running(now + duration::base()));
}
