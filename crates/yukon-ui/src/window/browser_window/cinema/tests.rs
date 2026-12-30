use super::*;
use crate::fieldkit::{LockScope, Panel, Row};
use crate::tests::support::{Browser, handle_of};
use gpui::{Keystroke, TestAppContext};

const PLAYER: [u16; 4] = [2000, 2000, 6000, 6000];

fn enter(cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open_themed(cx);
    let id = browser.active();
    browser
        .host
        .set_native_views(id, Some(handle_of(0x6300_4500)), None);
    browser.host.set_cinema_video(Some(PLAYER));
    browser.redraw(cx);
    browser.click(cx, "ntp-tools");
    browser.click(cx, "tools-category:5");
    browser.host.reply_to_tool(Panel {
        video: Some(PLAYER),
        rows: vec![Row::new("Video", "").button("Play", "cinema:enter")],
        ..Panel::default()
    });
    browser.click(cx, "tools-item-5");
    browser.redraw(cx);
    browser.click(cx, "tool-row-0-0");
    browser.redraw(cx);
    browser.drawn(cx, "cinema-mode");
    assert!(browser.bounds(cx, "ntp-tools").is_none());
    browser
}

#[test]
fn dimming_covers_exactly_the_area_outside_each_player_at_every_window_size() {
    for (width, height) in [(388., 510.), (1200., 760.), (1200.5, 800.25), (2560., 900.)] {
        for x in [0, 1, 1000, 3333, 5000, 9999] {
            for y in [0, 2000, 5000, 8333] {
                for w in [1, 1000, 5000, 10_000 - x] {
                    for h in [1, 800, 4000, 10_000 - y] {
                        let value = frame([x, y, w, h], width, height);
                        assert_eq!(value.is_some(), x + w <= 10_000 && y + h <= 10_000);
                        if let Some(video) = value {
                            let strips = crate::window::ambient::strips(video, width, height);
                            assert!(strips.iter().all(|r| r.w >= 0. && r.h >= 0.));
                            let area: f32 = strips.iter().map(|r| r.w * r.h).sum();
                            assert!((area + video.w * video.h - width * height).abs() <= 0.5);
                        }
                    }
                }
            }
        }
    }
    for value in [[0; 4], [u16::MAX; 4], [0, 1, 1, 0]] {
        assert!(frame(value, 1200., 800.).is_none());
    }
    for width in [0., f32::NAN, f32::INFINITY] {
        assert!(frame(PLAYER, width, 800.).is_none());
    }
}

#[gpui::test]
fn only_player_receives_native_clicks_and_exit_restores_the_original_tab(cx: &mut TestAppContext) {
    let browser = enter(cx);
    let before = browser.state();
    let center = browser.drawn(cx, "cinema-mode").center();
    let outside = browser.drawn(cx, "cinema-shade-1").center();
    assert!(
        cx.hit_test_native_view(browser.handle.into(), center)
            .is_some()
    );
    assert!(
        cx.hit_test_native_view(browser.handle.into(), outside)
            .is_none()
    );
    browser.click(cx, "cinema-stop");
    browser.redraw(cx);
    browser.drawn(cx, "ntp-tools");
    assert!(browser.bounds(cx, "cinema-mode").is_none());
    assert_eq!(
        before.active_tab(browser.window.as_str()).unwrap().id,
        browser.active()
    );
    assert_eq!(before.settings, browser.state().settings);
}

#[gpui::test]
fn escape_works_before_the_native_page_and_only_while_watching(cx: &mut TestAppContext) {
    let browser = enter(cx);
    let offer = |cx: &mut TestAppContext, chord: &'static str| {
        cx.update_window(browser.handle.into(), |_, window, cx| {
            window.offer_key_before_native_view(
                &KeyDownEvent {
                    keystroke: Keystroke::parse(chord).unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                },
                cx,
            )
        })
        .unwrap()
    };
    assert!(!offer(cx, "shift-escape"));
    assert!(offer(cx, "escape"));
    browser.redraw(cx);
    browser.drawn(cx, "ntp-tools");
    assert!(!offer(cx, "escape"));
}

#[gpui::test]
fn locking_or_changing_the_page_discards_the_session(cx: &mut TestAppContext) {
    let browser = enter(cx);
    browser.host.set_private_lock(Some(LockScope::Tab));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "cinema-mode").is_none());
    browser.host.set_private_lock(None);
    browser.redraw(cx);
    browser.drawn(cx, "ntp-tools");
    let browser = enter(cx);
    let old = browser.active();
    browser.new_tab(cx, "https://example.org/");
    browser.activate_tab(cx, &old);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "cinema-mode").is_none());
}

#[gpui::test]
fn the_mask_follows_resize_and_exits_after_the_player_is_gone(cx: &mut TestAppContext) {
    let browser = enter(cx);
    browser.host.set_cinema_video(Some([0, 500, 7000, 8000]));
    let tick = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(REFRESH);
        cx.run_until_parked();
        browser.redraw(cx);
    };
    tick(cx);
    assert!(browser.bounds(cx, "cinema-shade-1").is_none());
    cx.simulate_window_resize(
        browser.handle.into(),
        gpui::size(gpui::px(900.), gpui::px(600.)),
    );
    browser.redraw(cx);
    let shade = browser.drawn(cx, "cinema-shade-2");
    assert_eq!(shade.left(), gpui::px(630.));
    browser.host.set_cinema_video(None);
    tick(cx);
    tick(cx);
    browser.drawn(cx, "cinema-mode");
    tick(cx);
    browser.drawn(cx, "ntp-tools");
}
