use super::*;
use gpui::RenderImage;
use std::sync::Arc;
use yukon_state::tabs::Tab;
use yukon_state::windows::BrowserWindow;

#[test]
fn only_the_current_frame_of_the_same_regular_tab_can_publish_text() {
    let window = WindowId::new("source");
    let tab = TabId::new("photo");
    let other = TabId::new("other");
    let picture = Arc::new(RenderImage::new([image::Frame::new(
        image::RgbaImage::new(1, 1),
    )]));
    for mask in 0..256 {
        let profile = if mask & 1 == 0 {
            ProfileId::default_profile()
        } else {
            ProfileId::incognito(&window, &ProfileId::default_profile())
        };
        let mut host = BrowserWindow::new(window.clone(), WindowKind::Main, profile.clone(), 0);
        let active = if mask & 2 == 0 { &tab } else { &other };
        host.active_tab_ids.insert(profile.clone(), active.clone());
        let mut page = Tab::new(
            active.clone(),
            window.clone(),
            profile,
            "https://example.org",
            0,
        );
        page.live.loading = mask & 4 != 0;
        page.live.discarded = mask & 8 != 0;
        let mut state = BrowserState::default();
        Arc::make_mut(&mut state.windows).insert(window.clone(), Arc::new(host));
        Arc::make_mut(&mut state.tabs).insert(active.clone(), Arc::new(page));
        let shown = CaptureShown {
            current: mask & 16 == 0,
            frame: if mask & 32 == 0 { 1 } else { 2 },
            picture: (mask & 64 == 0).then(|| picture.clone()),
            tab: if mask & 128 == 0 {
                tab.clone()
            } else {
                other.clone()
            },
            picture_points: (1., 1.),
            lookup: None,
        };
        let original = source(&state, Some(&shown), &window, &tab, 1);
        assert_eq!(original.is_some(), mask == 0, "mask {mask:08b}");
        assert!(source(&state, None, &window, &tab, 1).is_none());
        if mask == 0 {
            let mut invalid = shown.clone();
            for edge in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                for points in [(edge, 1.), (1., edge)] {
                    invalid.picture_points = points;
                    assert!(source(&state, Some(&invalid), &window, &tab, 1).is_none());
                }
            }
            invalid.picture_points = (1., 1.);
            for count in [0, 2] {
                let frames = vec![image::Frame::new(image::RgbaImage::new(1, 1)); count];
                invalid.picture = Some(Arc::new(RenderImage::new(frames)));
                assert!(source(&state, Some(&invalid), &window, &tab, 1).is_none());
            }
            let page = Arc::make_mut(&mut state.tabs).get_mut(&tab).unwrap();
            Arc::make_mut(page).page.renew();
            assert_ne!(source(&state, Some(&shown), &window, &tab, 1), original);
        }
    }
}

#[test]
fn malformed_frames_do_not_reach_the_system_reader() {
    let sample = include_bytes!("platform/sample.png");
    assert!(bounded(sample));
    assert!(!bounded(&sample[..16]));
    assert!(!bounded(b""));
    assert!(!bounded(b"not an image"));
}
