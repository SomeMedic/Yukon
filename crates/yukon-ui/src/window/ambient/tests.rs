use super::*;
use std::time::Duration;

const CLEAR: Palette = [RgbaColor::TRANSPARENT; 3];
const RGB: [u32; 3] = [0xff0000, 0x00ff00, 0x0000ff];

#[test]
fn the_surround_fills_only_the_area_outside_the_page() {
    let page = Rect::new(220.0, 64.0, 980.0, 740.0);
    let edges = strips(page, 1220.0, 820.0);
    let area: f32 = edges.iter().map(|edge| edge.w * edge.h).sum();
    assert_eq!(area + page.w * page.h, 1220.0 * 820.0);
    assert!(edges.iter().all(|edge| {
        edge.right() <= page.x
            || edge.bottom() <= page.y
            || edge.x >= page.right()
            || edge.y >= page.bottom()
    }));
}

#[test]
fn motion_reduction_settles_without_video_polling_or_animation() {
    let now = motion_clock::now();
    let mut glow = Glow::new(CLEAR);
    glow.accept(Some((RGB, true)), CLEAR, true, now);
    assert_eq!(glow.colors(now), RGB.map(RgbaColor::hex));
    assert_eq!(glow.wake(now), None);
    assert!(!glow.ready(now + Duration::from_secs(60)));
}

#[test]
fn animated_samples_fade_and_do_not_overlap_or_redraw_between_changes() {
    let now = motion_clock::now();
    let mut glow = Glow::new(CLEAR);
    assert!(glow.ready(now));
    glow.pending = true;
    assert!(!glow.ready(now));
    assert_eq!(glow.wake(now), None);
    glow.pending = false;
    glow.accept(Some((RGB, true)), CLEAR, false, now);
    let mid = glow.colors(now + duration::SCENE / 2);
    assert!(mid.iter().all(|color| (color.a - 0.5).abs() < 0.001));
    let settled = now + Duration::from_secs(1);
    assert_eq!(glow.colors(settled), RGB.map(RgbaColor::hex));
    assert!(!glow.ready(settled));
    let video_due = settled + glow.wake(settled).unwrap();
    assert_eq!(video_due.duration_since(now), Duration::from_millis(1250));
    assert!(glow.ready(video_due));
    glow.accept(Some((RGB, false)), CLEAR, false, video_due);
    assert!(glow.wake(video_due).unwrap() > video_due.duration_since(now));
    glow.accept(None, CLEAR, false, video_due);
    assert_eq!(glow.colors(video_due + Duration::from_secs(1)), CLEAR);
}

#[test]
fn the_chrome_stays_translucent_in_both_appearances() {
    for dark in [true, false] {
        assert_eq!(glow::tint(RgbaColor::TRANSPARENT, dark).a, 0.0);
        let red = glow::tint(RgbaColor::hex(RGB[0]), dark);
        assert!(red.r > red.g && red.r > red.b);
        assert!(red.a > 0.0 && red.a < 0.4);
    }
}

#[test]
fn unavailable_colors_back_off_and_reduced_motion_stops_retrying() {
    let now = motion_clock::now();
    for reduced in [true, false] {
        let mut glow = Glow::new(CLEAR);
        let mut when = now;
        for _ in 0..3 {
            assert!(glow.ready(when));
            glow.accept(None, CLEAR, reduced, when);
            when += glow.wake(when).unwrap_or_default();
        }
        assert_eq!(glow.ready(when), !reduced);
        assert!(reduced || when.duration_since(now) > Duration::from_secs(20));
    }
}
