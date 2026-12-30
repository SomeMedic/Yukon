use super::home_tools::{check_picker, tap};
use super::*;
use yukon_ui::fieldkit::{Atmosphere, Curtain, LockScope, Panel, Row, Weather};
use yukon_ui::i18n::{self, Locale, t};

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        for theme in ["canoe", "carbon", "lagoon"] {
            for mode in ["light", "dark"] {
                let name = format!("{theme}-{mode}");
                let mut shot = Shot::open_unsettled(|host, window| {
                    host.enable_browser_themes();
                    host.dispatch(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("language", "ru")
                            .set("browserTheme", theme)
                            .set("appearance", mode),
                        from_sync: false,
                    });
                    host.set_ambient([0x16b8c5, 0x697fff, 0xf89652]);
                    let state = host.store().snapshot();
                    let tab = state.active_tab(window.as_str()).unwrap();
                    host.dispatch(Action::UpdatePage {
                        tab: tab.id.clone(),
                        update: yukon_state::actions::PageUpdate {
                            loading: Some(false),
                            title: Some("Клуэйн · Пешие маршруты".into()),
                            ..Default::default()
                        },
                    });
                    host.set_atmosphere(Atmosphere {
                        ambient: true,
                        dynamic: true,
                        ..Default::default()
                    });
                    host.set_minute(345);
                });
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(1200.), gpui::px(760.)),
                );
                shot.cx.simulate_window_activation(shot.handle, true);
                shot.host.stage(|data| {
                    data.frozen_picture = Some(super::inspection::page_image(1200, 750))
                });
                shot.settle();
                shot.save(&format!("ambient-{name}"), 0, 760);
                shot.host.stage(|data| data.frozen_picture = None);
                shot.act(Action::NewTab {
                    window: shot.window.clone(),
                    tab: NewTab::default(),
                });
                let mut last = None;
                for (minute, phase) in [
                    (345, "dawn"),
                    (480, "morning"),
                    (780, "day"),
                    (1110, "sunset"),
                    (1305, "night"),
                    (90, "aurora"),
                ] {
                    shot.host.set_minute(minute);
                    shot.settle();
                    let frame = shot.capture().0;
                    assert!(
                        last.as_ref().is_none_or(|old| &frame != old),
                        "{name} {phase}"
                    );
                    last = Some(frame);
                    shot.save(&format!("scene-{name}-{phase}"), 0, 760);
                }
                for (weather, label, minute) in [
                    (Weather::Rain, "rain", 1110),
                    (Weather::Snow, "snow", 1305),
                    (Weather::Fog, "fog", 480),
                    (Weather::Clouds, "clouds", 780),
                ] {
                    shot.host.set_minute(minute);
                    shot.host.set_atmosphere(Atmosphere {
                        dynamic: true,
                        weather,
                        ..Default::default()
                    });
                    shot.settle();
                    shot.save(&format!("weather-{name}-{label}"), 0, 760);
                }
                shot.host.set_minute(if mode == "dark" { 90 } else { 780 });
                shot.host.set_atmosphere(Atmosphere {
                    dynamic: true,
                    ..Default::default()
                });
                exercise(&mut shot, &name, false);
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(460.), gpui::px(660.)),
                );
                shot.settle();
                exercise(&mut shot, &format!("{name}-narrow"), true);
                shot.host.set_private_lock(Some(LockScope::Tab));
                shot.host.refuse_unlock(true);
                shot.settle();
                check_hidden(&mut shot);
                shot.save(&format!("lock-{name}-narrow"), 0, 660);
                tap(&mut shot, "unlock-private");
                check_hidden(&mut shot);
                assert!(drawn_now(&mut shot, "private-lock").is_some());
                shot.host.set_private_lock(Some(LockScope::Workspace));
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(1200.), gpui::px(760.)),
                );
                shot.settle();
                check_hidden(&mut shot);
                shot.save(&format!("lock-{name}"), 0, 760);
                shot.host.refuse_unlock(false);
                tap(&mut shot, "unlock-private");
                assert!(drawn_now(&mut shot, "ntp-tools").is_some());
                shot.host.set_curtain(Curtain::Hidden);
                shot.settle();
                check_hidden(&mut shot);
                assert!(drawn_now(&mut shot, "presentation-shield").is_some());
                shot.save(&format!("shield-{name}"), 0, 760);
            }
        }
    });
}

fn check_hidden(shot: &mut Shot) {
    for selector in [
        "ntp-tools",
        "ntp-customize",
        "tools-panel",
        "command-wheel",
        "url-field",
        "app-menu-button",
    ] {
        assert!(
            drawn_now(shot, selector).is_none(),
            "{selector} is still visible"
        );
    }
}

fn exercise(shot: &mut Shot, name: &str, narrow: bool) {
    let height = if narrow { 660 } else { 760 };
    tap(shot, "ntp-tools");
    for (index, count, label) in [(4, 6, "safety"), (5, 7, "style")] {
        tap(shot, &format!("tools-category:{index}"));
        check_picker(shot, !narrow, count);
        shot.save(&format!("{label}-{name}"), 0, height);
    }
    shot.host.reply_to_tool(Panel {
        rows: vec![
            Row::new(t("Command wheel"), t("Quick actions at the pointer"))
                .button(t("Open menu"), "wheel:open"),
        ],
        ..Panel::default()
    });
    tap(shot, "tools-item-3");
    tap(shot, "tool-row-0-0");
    assert!(drawn_now(shot, "tools-panel").is_none());
    assert!(drawn_now(shot, "command-wheel").is_some());
    let width = if narrow { 460. } else { 1200. };
    for index in 0..8 {
        let item = bounds_of(shot, &format!("command-wheel-item-{index}"));
        assert!(item.left() >= gpui::px(0.) && item.right() <= gpui::px(width));
        assert!(item.top() >= gpui::px(0.) && item.bottom() <= gpui::px(height as f32));
    }
    let at = bounds_of(shot, "command-wheel-item-2").center();
    shot.pointer(at);
    shot.save(&format!("wheel-{name}"), 0, height);
    click(shot, gpui::point(gpui::px(8.), gpui::px(8.)), 1);
    shot.settle();
    assert!(drawn_now(shot, "command-wheel").is_none());
}
