use super::*;
use yukon_ui::i18n::{self, Locale};

fn all_rows_fit(shot: &mut Shot) {
    let list = bounds_of(shot, "tools-list");
    for index in 0..7 {
        let item = bounds_of(shot, &format!("tools-item-{index}"));
        assert!(
            item.top() >= list.top() && item.bottom() <= list.bottom() + gpui::px(1.),
            "tool {index} at {item:?} outside {list:?}"
        );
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
                shot.settle();
                let bounds = bounds_of(&mut shot, "tools-panel");
                assert!(bounds.top() >= gpui::px(0.) && bounds.right() <= gpui::px(1200.));
                all_rows_fit(&mut shot);
                shot.save(&format!("tools-{theme}-{mode}"), 0, 760);
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(460.), gpui::px(660.)),
                );
                shot.settle();
                let bounds = bounds_of(&mut shot, "tools-panel");
                assert!(bounds.left() >= gpui::px(0.) && bounds.right() <= gpui::px(460.));
                assert!(bounds.top() >= gpui::px(0.) && bounds.bottom() <= gpui::px(660.));
                all_rows_fit(&mut shot);
                shot.save(&format!("tools-{theme}-{mode}-narrow"), 0, 660);
                let at = bounds_of(&mut shot, "tools-close").center();
                click(&mut shot, at, 1);
                shot.settle();
                assert!(drawn_now(&mut shot, "tools-panel").is_none());
            }
        }
    });
}
