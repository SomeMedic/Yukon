use super::*;
use yukon_ui::i18n::{self, Locale};
use yukon_ui::mock::HostCall;
use yukon_ui::window::page_overlays::{OfflineDocument, PageOverlay};

pub(super) fn shoot(dir: PathBuf) {
    assert!(
        dir.is_absolute(),
        "YUKON_OFFLINE_SHOTS needs an absolute path"
    );
    std::fs::create_dir_all(&dir).expect("a writable folder for offline screenshots");
    i18n::with_locale(Locale::Russian, || {
        for theme in ["lagoon", "carbon", "canoe"] {
            for appearance in ["light", "dark"] {
                let mut shot = Shot::open_unsettled(|host, window| {
                    host.enable_browser_themes();
                    host.dispatch(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("language", "ru")
                            .set("browserTheme", theme)
                            .set("appearance", appearance),
                        from_sync: false,
                    });
                    let state = host.store().snapshot();
                    let tab = state.active_tab(window.as_str()).unwrap();
                    host.set_page_overlay(
                        tab.id.clone(),
                        PageOverlay {
                            offline: Some(OfflineDocument {
                                engine: 1,
                                url: tab.url.as_str().into(),
                            }),
                            ..Default::default()
                        },
                    );
                });
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(1360.), gpui::px(852.)),
                );
                shot.settle();
                let name = format!("{theme}-{appearance}-15-offline");
                let reload = drawn_now(&mut shot, "offline-reload")
                    .unwrap_or_else(|| panic!("{name} needs a reload button"))
                    .center();
                assert!(drawn_now(&mut shot, "offline-downloads").is_some());
                assert!(drawn_now(&mut shot, "offline-details").is_some());
                let (image, scale) = shot.capture();
                assert_eq!(
                    image.dimensions(),
                    ((1360. * scale) as u32, (852. * scale) as u32)
                );
                let path = dir.join(format!("{name}.png"));
                image.save(&path).expect("save the offline screenshot");
                eprintln!("MockUiHost {}", path.display());
                let _ = shot.host.take_calls();
                shot.pointer(reload);
                click(&mut shot, reload, 1);
                assert!(
                    shot.host
                        .take_calls()
                        .iter()
                        .any(|call| matches!(call, HostCall::Reload { hard: false, .. })),
                    "{name} must send a reload"
                );
            }
        }
    });
}
