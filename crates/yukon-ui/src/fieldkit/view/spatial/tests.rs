use super::*;
use crate::fieldkit::{Editor, Panel};
use crate::tests::support::Browser;
use gpui::{Keystroke, Modifiers, TestAppContext, point};

const WIDE: Rect = Rect::new(0., 0., 1100., 624.);
const TALL: Rect = Rect::new(0., 0., 420., 516.);

fn fixture(tabs: usize, docs: usize, notes: usize) -> Vec<SpatialItem> {
    [
        (SpatialKind::Tab, "focus:tab", tabs),
        (SpatialKind::Document, "snapshot:read:uuid:0", docs),
        (SpatialKind::Note, "note:edit:5", notes),
    ]
    .into_iter()
    .flat_map(|(kind, action, number)| {
        (0..number).map(move |i| SpatialItem {
            kind,
            action: action.to_owned(),
            title: format!("Item {i}"),
            detail: "Yukon".into(),
        })
    })
    .collect()
}

#[test]
fn every_combination_of_cluster_sizes_fits_without_overlap() {
    for tabs in 0..=7 {
        for docs in 0..=7 {
            for notes in 0..=7 {
                let items = fixture(tabs, docs, notes);
                let atlas = Atlas::build(&items);
                for view in [WIDE, TALL, Rect::new(0., 0., 320., 120.)] {
                    let scene = atlas.choose(view).0;
                    let pose = scene.centered(view, scene.fit(view));
                    assert_eq!(items.len(), scene.slots.len());
                    let mut visible = Vec::<Rect>::new();
                    for slot in scene
                        .slots
                        .iter()
                        .chain(scene.groups.iter().map(|g| &g.bounds))
                    {
                        let rect = pose.project(*slot);
                        assert!(rect.x >= 0. && rect.y >= 0.);
                        assert!(rect.right() <= view.w && rect.bottom() <= view.h);
                        for neighbor in &visible {
                            assert!(
                                rect.x >= neighbor.right()
                                    || rect.y >= neighbor.bottom()
                                    || rect.right() <= neighbor.x
                                    || rect.bottom() <= neighbor.y
                            );
                        }
                        visible.push(rect);
                    }
                }
            }
        }
    }
}

#[test]
fn first_view_keeps_headings_on_screen_on_compact_and_crowded_boards() {
    for view in [WIDE, Rect::new(0., 0., 444., 508.)] {
        for tabs in [6, 500] {
            let camera = Camera::load(&fixture(tabs, 3, 3));
            let scene = camera.atlas.choose(view).0;
            let pose = camera.pose(view);
            let heading = pose.project(scene.groups[0].bounds);
            assert!(heading.x >= 0. && heading.y >= 0.);
            let first = pose.project(scene.slots[0]);
            assert!(first.right() <= view.w && first.bottom() <= view.h);
            if tabs == 6 {
                assert!(scene.slots.iter().all(|slot| {
                    let tile = pose.project(*slot);
                    tile.right() <= view.w && tile.bottom() <= view.h
                }));
            }
        }
    }
}

#[test]
fn cursor_zoom_is_reversible_and_never_escapes_bounds() {
    let mut camera = Camera::load(&fixture(8, 2, 1));
    let before = camera.pose(WIDE);
    let anchor = (300., 200.);
    camera.zoom(WIDE, STEP, anchor);
    let zoomed = camera.pose(WIDE);
    assert!(
        ((anchor.0 - before.x) / before.zoom - (anchor.0 - zoomed.x) / zoomed.zoom).abs() < 0.001
    );
    assert!(
        ((anchor.1 - before.y) / before.zoom - (anchor.1 - zoomed.y) / zoomed.zoom).abs() < 0.001
    );
    camera.zoom(WIDE, 1. / STEP, anchor);
    let after = camera.pose(WIDE);
    assert!((after.x - before.x).abs() < 0.001);
    assert!((after.y - before.y).abs() < 0.001);
    for invalid in [0., -1., f32::NAN, f32::INFINITY] {
        camera.zoom(WIDE, invalid, anchor);
        assert_eq!(camera.pose(WIDE), after);
    }
    camera.zoom(WIDE, 1000., anchor);
    assert_eq!(camera.pose(WIDE).zoom, geometry::MAX);
    camera.zoom(WIDE, 0.001, anchor);
    assert_eq!(
        camera.pose(WIDE).zoom,
        camera.atlas.choose(WIDE).0.minimum(WIDE)
    );
}

#[test]
fn directional_selection_tracks_geometry_and_handles_resized_large_maps() {
    let mut camera = Camera::load(&fixture(1600, 96, 512));
    for view in [TALL, WIDE] {
        camera.apply(Motion::First, view);
        camera.apply(Motion::Direction(1., 0.), view);
        assert_eq!(camera.selected, 1);
        camera.apply(Motion::Direction(0., 1.), view);
        assert!(camera.selected > 1);
        camera.apply(Motion::Direction(0., -1.), view);
        assert_eq!(camera.selected, 1);
        camera.apply(Motion::First, view);
        camera.apply(Motion::Previous, view);
        assert_eq!(camera.selected, 2207);
        let scene = camera.atlas.choose(view).0;
        assert!(geometry::intersects(
            camera.pose(view).project(scene.slots[2207]),
            view
        ));
        camera.apply(Motion::Next, view);
        assert_eq!(camera.selected, 0);
        camera.apply(Motion::Fit, view);
        let scene = camera.atlas.choose(view).0;
        let pose = camera.pose(view);
        assert!(
            scene
                .slots
                .iter()
                .all(|slot| geometry::intersects(pose.project(*slot), view))
        );
        camera.apply(Motion::Reset, view);
        assert_eq!(camera.pose(view).zoom, 1.);
    }
}

#[test]
fn scroll_ignores_invalid_inputs_and_trackpad_momentum() {
    let mut camera = Camera::load(&fixture(10, 0, 0));
    let before = camera.pose(WIDE);
    let mut event = ScrollEvent {
        position: point(px(450.), px(300.)),
        delta: ScrollDelta::Lines(point(0., 2.)),
        momentum_phase: ScrollPhase::Changed,
        ..Default::default()
    };
    camera.scroll(&event, WIDE);
    assert_eq!(camera.pose(WIDE), before);
    event.momentum_phase = ScrollPhase::None;
    event.delta = ScrollDelta::Lines(point(0., f32::NAN));
    camera.scroll(&event, WIDE);
    assert_eq!(camera.pose(WIDE), before);
    event.delta = ScrollDelta::Pixels(point(px(0.), px(40.)));
    camera.scroll(&event, WIDE);
    assert!(camera.pose(WIDE).zoom > before.zoom);
}

#[test]
fn shortcuts_do_not_claim_browser_chords_or_repeated_activation() {
    let press = |name, is_held| KeyDownEvent {
        keystroke: Keystroke::parse(name).unwrap(),
        is_held,
        prefer_character_input: false,
    };
    for chord in ["cmd-0", "cmd-=", "ctrl-tab", "alt-left", "cmd-w"] {
        assert_eq!(key(&press(chord, false)), None);
    }
    assert_eq!(key(&press("enter", true)), None);
    assert_eq!(
        key(&press("shift-tab", false)),
        Some(Input::Move(Motion::Previous))
    );
    assert_eq!(key(&press("enter", false)), Some(Input::Open));
}

#[test]
fn only_reading_actions_cross_into_other_tools() {
    let mut items = fixture(1, 1, 1);
    assert_eq!(route(&items[0]), Some((Tool::Spatial, "focus:tab")));
    assert_eq!(route(&items[1]), Some((Tool::Snapshots, "read:uuid:0")));
    assert_eq!(route(&items[2]), Some((Tool::Notes, "edit:5")));
    for item in &mut items {
        for name in ["note:remove:5", "snapshot:remove:uuid", "note:update:5", ""] {
            item.action = name.to_owned();
            assert!(route(item).is_none());
        }
    }
}

fn open(cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open_themed(cx);
    browser.click(cx, "ntp-tools");
    browser.click(cx, "tools-category:5");
    browser.host.reply_to_tool(Panel {
        spatial: fixture(1, 1, 1),
        ..Default::default()
    });
    browser.click(cx, "tools-item-6");
    browser.redraw(cx);
    browser.drawn(cx, "spatial-overview");
    browser
}

#[gpui::test]
fn compass_zoom_pan_and_escape_leave_the_page_untouched(cx: &mut TestAppContext) {
    let browser = open(cx);
    let tab = browser.active();
    let before = browser.drawn(cx, "spatial-card-0");
    browser.click(cx, "spatial-zoom-in");
    browser.redraw(cx);
    let rect = browser.drawn(cx, "spatial-card-0");
    assert!(rect.size.width > before.size.width);
    let start = rect.center();
    let end = start + point(px(32.), px(24.));
    {
        let mut visual = browser.visual(cx);
        visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::none());
        visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        visual.run_until_parked();
    }
    browser.redraw(cx);
    let moved = browser.drawn(cx, "spatial-card-0");
    assert!(moved.origin.x > rect.origin.x);
    assert_eq!(browser.host.last_tool_action().as_deref(), Some(""));
    browser.click(cx, "spatial-fit");
    browser.redraw(cx);
    browser.drawn(cx, "spatial-card-2");
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "spatial-overview").is_none());
    assert_eq!(browser.active(), tab);
}

#[gpui::test]
fn card_and_keyboard_open_the_existing_snapshot_reader_and_note_editor(cx: &mut TestAppContext) {
    let browser = open(cx);
    browser.host.reply_to_tool(Panel::new("Saved document"));
    browser.click(cx, "spatial-card-1");
    browser.redraw(cx);
    assert_eq!(
        browser.host.last_tool_action().as_deref(),
        Some("read:uuid:0")
    );
    assert!(browser.bounds(cx, "spatial-overview").is_none());
    browser.drawn(cx, "tools-panel");
    browser.click(cx, "tools-close");
    let browser = open(cx);
    browser.host.reply_to_tool(Panel {
        editor: Some(Editor {
            text: "A note".into(),
            save: "update:5".into(),
        }),
        ..Default::default()
    });
    browser.keys(cx, "end enter");
    browser.redraw(cx);
    assert_eq!(browser.host.last_tool_action().as_deref(), Some("edit:5"));
    browser.drawn(cx, "tools-note-editor");
}
