use super::*;
use yukon_ui::i18n::{self, Locale};

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        for theme in ["lagoon", "carbon", "canoe"] {
            for appearance in ["light", "dark"] {
                let mut shot = Shot::open_unsettled(|host, window| {
                    host.enable_browser_themes();
                    let tabs = titled_tabs(host, window, 4);
                    host.dispatch(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("language", "ru")
                            .set("browserTheme", theme)
                            .set("appearance", appearance),
                        from_sync: false,
                    });
                    for (tab, title) in tabs.into_iter().zip(["Северное радио", "Звуки леса"])
                    {
                        host.dispatch(Action::UpdatePage {
                            tab,
                            update: yukon_state::PageUpdate {
                                title: Some(title.into()),
                                audible: Some(true),
                                ..Default::default()
                            },
                        });
                    }
                });
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(1200.), gpui::px(760.)),
                );
                shot.settle();
                let button = if theme == "lagoon" {
                    "toolbar-tabs"
                } else {
                    "rail-overview"
                };
                let at = bounds_of(&mut shot, button).center();
                click(&mut shot, at, 1);
                let at = bounds_of(&mut shot, "tabs-filter-audio").center();
                click(&mut shot, at, 1);
                shot.settle();
                assert!(drawn_now(&mut shot, "search-row:1").is_some());
                assert!(drawn_now(&mut shot, "search-row:2").is_none());
                shot.save(&format!("tabs-{theme}-{appearance}"), 0, 760);
                if appearance == "dark" {
                    shot.cx.simulate_window_resize(
                        shot.handle,
                        gpui::size(gpui::px(460.), gpui::px(680.)),
                    );
                    shot.settle();
                    let bounds = bounds_of(&mut shot, "tabs-filter-sleeping");
                    assert!(bounds.right() <= gpui::px(460.));
                    assert!(bounds.left() >= gpui::px(0.));
                    shot.save(&format!("tabs-{theme}-compact"), 0, 680);
                }
            }
        }
    });
}
