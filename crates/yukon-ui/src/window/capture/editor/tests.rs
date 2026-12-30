use super::paint::{Backdrop, Brush, Change, History, Stroke, raster};
use super::surface::Layout;
use crate::primitives::theme_bridge::hsla;
use crate::window::layout::Rect;
use image::{Rgba, RgbaImage};

fn stroke(brush: Brush) -> Change {
    let ink = hsla(yukon_theme::tokens::LIGHT.destructive);
    Change::Stroke(Stroke {
        brush,
        ink,
        width: 3.,
        points: vec![(10., 10.), (45., 30.)],
    })
}

#[test]
fn the_canvas_matches_the_source_at_every_scale_and_inset() {
    for (width, height) in [(240., 270.), (510., 320.), (1512., 930.)] {
        let pane = Rect::new(67., 50., width, height);
        let placement = Layout::fit(pane, (1400., 1000.), 100.);
        assert!(placement.image.right() < width && placement.image.bottom() < height);
        assert_eq!(placement.local(0., 0.), (0., 0.));
        let content = placement.content;
        let (x, y) = placement.local(content.x + content.w * 0.25, content.y + content.h * 0.5);
        assert!((x - 300.).abs() < 0.001 && (y - 400.).abs() < 0.001);
    }
}

#[test]
fn annotation_preserves_the_original_and_undo_redo_is_lossless() {
    let base = RgbaImage::new(60, 40);
    let mut history = History::default();
    for brush in [Brush::Arrow, Brush::Pen, Brush::Box] {
        history.push(stroke(brush));
        let after = raster(&base, &history.past).0;
        assert_ne!(after, base);
        assert!(history.undo(false));
        assert_eq!(raster(&base, &history.past).0, base);
        assert!(history.undo(true));
        assert_eq!(raster(&base, &history.past).0, after);
        assert!(history.undo(false));
    }
    history.push(stroke(Brush::Box));
    assert!(!history.undo(true));
}

#[test]
fn a_reverse_blur_affects_only_the_requested_patch() {
    let base = RgbaImage::from_fn(60, 40, |x, y| Rgba([((x + y) % 2 * 255) as u8; 4]));
    let Change::Stroke(mut s) = stroke(Brush::Blur) else {
        unreachable!()
    };
    s.points.reverse();
    let result = raster(&base, &[Change::Stroke(s)]).0;
    for (x, y, pixel) in result.enumerate_pixels() {
        if (10..45).contains(&x) && (10..30).contains(&y) {
            assert_ne!(pixel, base.get_pixel(x, y));
        } else {
            assert_eq!(pixel, base.get_pixel(x, y));
        }
    }
}

#[test]
fn a_background_is_padding_and_does_not_replace_the_image() {
    let base = RgbaImage::from_pixel(100, 40, Rgba([9, 15, 23, 255]));
    let mut history = History::default();
    history.push(Change::Background(Some(Backdrop {
        start: hsla(yukon_theme::tokens::LIGHT.destructive),
        end: hsla(yukon_theme::tokens::LIGHT.success),
    })));
    let (result, margin) = raster(&base, &history.past);
    assert_eq!(result.dimensions(), (100 + 2 * margin, 40 + 2 * margin));
    assert_eq!(result.get_pixel(margin, margin), base.get_pixel(0, 0));
    assert_ne!(result.get_pixel(0, 0), result.get_pixel(99, 0));
    history.push(Change::Background(None));
    assert!(history.background().is_none());
    assert_eq!(raster(&base, &history.past).0, base);
    history.undo(false);
    assert!(history.background().is_some());
}

use crate::tests::support::Browser;
use crate::window::capture::{CaptureMode, CaptureShown};
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};

fn drag(browser: &Browser, cx: &mut TestAppContext, selector: &'static str) {
    let area = browser.drawn(cx, selector);
    let from = area.origin + point(px(6.), px(6.));
    let to = area.center();
    let mut surface = browser.visual(cx);
    surface.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    surface.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    surface.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    surface.run_until_parked();
    browser.redraw(cx);
}

fn start(browser: &Browser, cx: &mut TestAppContext, mode: CaptureMode) {
    browser.host.set_capture_reply(mode, "source");
    browser.host.set_capture_shown(Some(CaptureShown {
        tab: browser.active(),
        frame: 31,
        current: true,
        picture: Some(std::sync::Arc::new(gpui::RenderImage::new([
            image::Frame::new(RgbaImage::new(240, 160)),
        ]))),
        picture_points: (960., 640.),
        lookup: None,
    }));
    browser.redraw(cx);
    drag(browser, cx, "capture-overlay");
}

#[gpui::test]
fn the_selection_opens_an_editable_image_with_reversible_marks(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    start(&browser, cx, CaptureMode::Shot);
    drag(&browser, cx, "shot-canvas");
    let edits = |cx: &mut TestAppContext| {
        browser.view(cx, |view| {
            let editor = view.capture.editor.as_ref().unwrap();
            assert!(editor.ready());
            editor.history.past.len()
        })
    };
    assert_eq!(edits(cx), 1);
    browser.click(cx, "shot-background");
    assert_eq!(edits(cx), 2);
    assert!(browser.view(cx, |v| {
        v.capture
            .editor
            .as_ref()
            .is_some_and(|e| e.history.background().is_some())
    }));
    browser.click(cx, "shot-undo");
    assert_eq!(edits(cx), 1);
    browser.click(cx, "shot-redo");
    assert_eq!(edits(cx), 2);
    browser.keys(cx, "escape");
    assert!(browser.bounds(cx, "shot-editor").is_none());
    assert!(browser.view(cx, |v| v.capture.editor.is_none()));
}

#[gpui::test]
fn selection_sends_text_only_to_the_recognizer_view(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    start(&browser, cx, CaptureMode::Ocr);
    assert!(browser.bounds(cx, "capture-ocr-copy").is_some());
    assert!(browser.bounds(cx, "shot-editor").is_none());
    browser.new_tab(cx, "https://other.example/");
    browser.redraw(cx);
    assert!(browser.view(cx, |v| !v.capture.preview_open()));
}
