use super::*;
use yukon_ui::i18n::{self, Locale};
use yukon_ui::window::capture::{CaptureMode, CaptureShown};

fn drag(shot: &mut Shot, selector: &str, from: (f32, f32), to: (f32, f32)) {
    let area = bounds_of(shot, selector);
    let at = |(x, y): (f32, f32)| {
        gpui::point(
            area.left() + area.size.width * x,
            area.top() + area.size.height * y,
        )
    };
    for input in [
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: at(from),
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        }),
        PlatformInput::MouseMove(MouseMoveEvent {
            pressed_button: Some(MouseButton::Left),
            position: at(to),
            modifiers: Modifiers::none(),
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: at(to),
            modifiers: Modifiers::none(),
            click_count: 1,
        }),
    ] {
        mouse(shot, input);
    }
    shot.settle();
}

fn tap(shot: &mut Shot, selector: &str) {
    let at = bounds_of(shot, selector).center();
    press(shot, at);
}

fn stage(mode: CaptureMode) -> Shot {
    let mut shot = Shot::open_unsettled(|host, window| {
        host.enable_browser_themes();
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("language", "ru")
                .set("browserTheme", "canoe")
                .set("appearance", "dark"),
            from_sync: false,
        });
        host.dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab::default(),
        });
    });
    shot.cx
        .simulate_window_resize(shot.handle, gpui::size(gpui::px(1200.), gpui::px(760.)));
    shot.settle();
    let (mut image, _) = shot.capture();
    if mode == CaptureMode::Ocr {
        let w = image.width();
        let h = image.height();
        image = image::imageops::crop_imm(&image, 0, h * 7 / 100, w, h * 4 / 5).to_image();
    }
    for p in image.pixels_mut() {
        p.0.swap(0, 2);
    }
    let picture = Arc::new(gpui::RenderImage::new([image::Frame::new(image)]));
    shot.act(Action::NewTab {
        window: shot.window.clone(),
        tab: NewTab {
            url: Some("https://capture.example/preview".to_owned()),
            ..Default::default()
        },
    });
    let tab = shot
        .host
        .store()
        .snapshot()
        .active_tab(shot.window.as_str())
        .unwrap()
        .id
        .clone();
    shot.host
        .set_capture_reply(mode, "Yukon\nПоиск или адрес сайта");
    shot.host.set_capture_shown(Some(CaptureShown {
        tab,
        frame: 1,
        current: true,
        picture: Some(picture),
        picture_points: (1200., 760.),
        lookup: None,
    }));
    shot
}

fn check_layout(shot: &mut Shot) {
    let pane = drawn_now(shot, "shot-editor").unwrap();
    let canvas = drawn_now(shot, "shot-canvas").unwrap();
    for target in [
        "shot-cancel",
        "shot-undo",
        "shot-redo",
        "shot-save",
        "shot-copy",
        "shot-brush",
        "shot-background",
        "shot-canvas",
    ] {
        let control = drawn_now(shot, target).unwrap_or_else(|| panic!("missing {target}"));
        assert!(
            control.left() >= pane.left() && control.right() <= pane.right(),
            "{target} crosses a side of the editor"
        );
        assert!(
            control.top() >= pane.top() && control.bottom() <= pane.bottom(),
            "{target} crosses the top or bottom of the editor"
        );
        if matches!(target, "shot-brush" | "shot-background") {
            assert!(
                canvas.bottom() <= control.top(),
                "{target} overlaps the canvas"
            );
        } else if target != "shot-canvas" {
            assert!(
                control.bottom() <= canvas.top(),
                "{target} overlaps the canvas"
            );
        }
    }
}

fn check_ocr(shot: &mut Shot, width: f32, height: f32) {
    let modal = drawn_now(shot, "capture-ocr").expect("the recognition dialog");
    let copy = drawn_now(shot, "capture-ocr-copy").expect("the copy button");
    for area in [modal, copy] {
        assert!(area.left() >= gpui::px(0.) && area.right() <= gpui::px(width));
        assert!(area.top() >= gpui::px(0.) && area.bottom() <= gpui::px(height));
    }
    assert!(modal.contains(&copy.center()));
}

fn check_themes(shot: &mut Shot, mode: CaptureMode) {
    for (width, height, suffix) in [(1200., 760, ""), (460., 660, "-narrow")] {
        shot.cx.simulate_window_resize(
            shot.handle,
            gpui::size(gpui::px(width), gpui::px(height as f32)),
        );
        shot.settle();
        for theme in ["lagoon", "carbon", "canoe"] {
            for appearance in ["light", "dark"] {
                shot.act(Action::UpdateSettings {
                    patch: SettingsPatch::new()
                        .set("browserTheme", theme)
                        .set("appearance", appearance),
                    from_sync: false,
                });
                let scene = if mode == CaptureMode::Ocr {
                    check_ocr(shot, width, height as f32);
                    "ocr"
                } else {
                    check_layout(shot);
                    "editor"
                };
                shot.save(
                    &format!("capture-{scene}-{theme}-{appearance}{suffix}"),
                    0,
                    height,
                );
            }
        }
    }
}

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        let mut shot = stage(CaptureMode::Shot);
        drag(&mut shot, "capture-overlay", (0.025, 0.07), (0.975, 0.88));
        let initial = bounds_of(&mut shot, "shot-canvas");
        tap(&mut shot, "shot-background");
        let inset = bounds_of(&mut shot, "shot-canvas");
        assert!(inset.size.width < initial.size.width);
        tap(&mut shot, "shot-undo");
        assert_eq!(bounds_of(&mut shot, "shot-canvas"), initial);
        tap(&mut shot, "shot-redo");
        assert_eq!(bounds_of(&mut shot, "shot-canvas"), inset);
        drag(&mut shot, "shot-canvas", (0.57, 0.52), (0.77, 0.25));
        tap(&mut shot, "shot-brush:2");
        drag(&mut shot, "shot-canvas", (0.038, 0.085), (0.39, 0.235));
        shot.pointer(gpui::point(gpui::px(12.), gpui::px(12.)));
        shot.save("capture-editor", 0, 760);
        check_themes(&mut shot, CaptureMode::Shot);
        key(&mut shot, "escape");
        assert!(drawn(&mut shot, "shot-editor").is_none());
        let mut shot = stage(CaptureMode::Ocr);
        drag(&mut shot, "capture-overlay", (0.05, 0.05), (0.57, 0.38));
        assert!(drawn(&mut shot, "capture-ocr-copy").is_some());
        shot.save("capture-ocr", 0, 760);
        check_themes(&mut shot, CaptureMode::Ocr);
        key(&mut shot, "escape");
        assert!(drawn(&mut shot, "capture-ocr").is_none());
    });
}
