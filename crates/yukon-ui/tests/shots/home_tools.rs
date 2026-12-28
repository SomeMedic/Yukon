use super::*;
use yukon_ui::i18n::{self, Locale};

fn check_picker(shot: &mut Shot, grid: bool) {
    let panel = drawn_now(shot, "tools-panel").unwrap();
    for button in ["ntp-tools", "ntp-customize"] {
        assert!(panel.bottom() < drawn_now(shot, button).unwrap().top());
    }
    let list = drawn_now(shot, "tools-list").unwrap();
    let pixel = gpui::px(1.);
    let mut previous: Option<gpui::Bounds<Pixels>> = None;
    for index in 0..7 {
        let item = drawn_now(shot, &format!("tools-item-{index}")).unwrap();
        assert!(
            item.top() >= list.top()
                && item.bottom() <= list.bottom() + pixel
                && item.left() >= list.left()
                && item.right() <= list.right() + pixel,
            "tool {index} at {item:?} outside {list:?}"
        );
        let right_column = grid && index != 0 && index % 2 == 0;
        if !right_column {
            assert!(item.left() <= list.left() + pixel);
        }
        if !grid || index == 0 || right_column {
            assert!(
                item.right() >= list.right() - pixel,
                "short row {index}: {item:?} in {list:?}"
            );
        }
        if let Some(prev) = previous {
            if right_column {
                assert_eq!(item.top(), prev.top());
                assert_eq!(item.bottom(), prev.bottom());
                assert!(item.left() > prev.right());
            } else {
                assert!(item.top() > prev.bottom());
            }
        }
        let name = drawn_now(shot, &format!("tools-name-{index}")).unwrap();
        let hint = drawn_now(shot, &format!("tools-hint-{index}")).unwrap();
        assert!(item.top() <= name.top() && name.bottom() <= hint.top() + pixel);
        assert!(hint.bottom() <= item.bottom() + pixel);
        for text in [name, hint] {
            assert!(text.left() >= item.left() && text.right() <= item.right() + pixel);
        }
        previous = Some(item);
    }
}

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        for theme in ["lagoon", "carbon", "canoe"] {
            for mode in ["light", "dark"] {
                let mut shot = Shot::open_unsettled(|host, window| {
                    host.enable_browser_themes();
                    host.dispatch(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("language", "ru")
                            .set("browserTheme", theme)
                            .set("appearance", mode),
                        from_sync: false,
                    });
                    host.dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab::default(),
                    });
                });
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(1200.), gpui::px(760.)),
                );
                shot.settle();
                let at = bounds_of(&mut shot, "ntp-tools").center();
                assert!(!bounds_of(&mut shot, "ntp-customize").contains(&at));
                click(&mut shot, at, 1);
                shot.pointer(gpui::point(gpui::px(10.), gpui::px(10.)));
                let bounds = bounds_of(&mut shot, "tools-panel");
                assert!(bounds.top() >= gpui::px(0.) && bounds.right() <= gpui::px(1200.));
                check_picker(&mut shot, true);
                shot.save(&format!("tools-{theme}-{mode}"), 0, 760);
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(460.), gpui::px(660.)),
                );
                shot.settle();
                let bounds = bounds_of(&mut shot, "tools-panel");
                assert!(bounds.left() >= gpui::px(0.) && bounds.right() <= gpui::px(460.));
                assert!(bounds.top() >= gpui::px(0.) && bounds.bottom() <= gpui::px(660.));
                check_picker(&mut shot, false);
                shot.save(&format!("tools-{theme}-{mode}-narrow"), 0, 660);
                let at = bounds_of(&mut shot, "tools-close").center();
                click(&mut shot, at, 1);
                shot.settle();
                assert!(drawn_now(&mut shot, "tools-panel").is_none());
            }
        }
    });
}
