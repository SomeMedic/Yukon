use super::*;
use std::path::Path;
use yukon_engine::PermissionResult;
use yukon_ui::host_data::ExtensionInstallView;
use yukon_ui::i18n::{self, Locale};
use yukon_ui::mock::HostCall;
use yukon_ui::site::SitePage;
use yukon_ui::site::model::PermissionAsk;

const EXTENSION_REQUEST: &str = "mock-extension-install";
const LOCATION_REQUEST: &str = "mock-geolocation";

pub(super) fn shoot(dir: PathBuf) {
    assert!(
        dir.is_absolute(),
        "YUKON_PROMPT_SHOTS must be an absolute directory"
    );
    std::fs::create_dir_all(&dir).expect("a writable folder for prompt screenshots");
    i18n::with_locale(Locale::Russian, || {
        for theme in ["lagoon", "carbon", "canoe"] {
            for appearance in ["light", "dark"] {
                for location in [false, true] {
                    review(&dir, theme, appearance, location);
                }
            }
        }
    });
}

fn review(dir: &Path, theme: &str, appearance: &str, location: bool) {
    let mut shot = Shot::open_unsettled(|host, window| {
        host.enable_browser_themes();
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("language", "ru")
                .set("browserTheme", theme)
                .set("appearance", appearance),
            from_sync: false,
        });
        let url = if location {
            "https://maps.example/"
        } else {
            "https://addons.example/"
        };
        host.dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                ..Default::default()
            },
        });
        if location {
            let tab = host
                .store()
                .snapshot()
                .active_tab(window.as_str())
                .unwrap()
                .id
                .clone();
            host.set_site_page(
                tab,
                Some(SitePage {
                    permission: Some(PermissionAsk {
                        id: LOCATION_REQUEST.into(),
                        origin: "https://maps.example".into(),
                        permissions: vec!["location".into()],
                    }),
                    ..Default::default()
                }),
            );
        } else {
            host.set_extension_install(
                window.clone(),
                ExtensionInstallView {
                    request_id: EXTENSION_REQUEST.into(),
                    name: "Полка".into(),
                    kind: "install".into(),
                    icon: None,
                    permissions: vec![
                        "Просматривать и менять закладки".into(),
                        "Читать открытую страницу по нажатию".into(),
                    ],
                },
            );
        }
    });
    shot.cx
        .simulate_window_resize(shot.handle, gpui::size(gpui::px(1360.), gpui::px(852.)));
    shot.settle();
    let accept = appearance == "light";
    let (scene, detail, button) = if location {
        (
            "14-allow",
            "permission-remember",
            if accept {
                "prompt-allow"
            } else {
                "prompt-block"
            },
        )
    } else {
        (
            "16-extension",
            "install-permissions",
            if accept {
                "install-accept"
            } else {
                "install-cancel"
            },
        )
    };
    let name = format!("{theme}-{appearance}-{scene}");
    assert_eq!(i18n::active(), Locale::Russian);
    assert!(
        drawn_now(&mut shot, detail).is_some(),
        "{name} must show the requested access"
    );
    let at = drawn_now(&mut shot, button)
        .unwrap_or_else(|| panic!("{name} must show {button}"))
        .center();
    let (image, scale) = shot.capture();
    assert_eq!(
        image.dimensions(),
        ((1360. * scale) as u32, (852. * scale) as u32)
    );
    let path = dir.join(format!("{name}.png"));
    image
        .save(&path)
        .expect("the prompt screenshot can be saved");
    eprintln!("MockUiHost {}", path.display());

    let decisions = |shot: &Shot| {
        shot.host
            .take_calls()
            .into_iter()
            .filter(|call| {
                matches!(
                    call,
                    HostCall::Permission { .. } | HostCall::ResolveInstall(..)
                )
            })
            .collect::<Vec<_>>()
    };
    assert!(
        decisions(&shot).is_empty(),
        "{name} sent an unsolicited answer"
    );
    shot.pointer(at);
    click(&mut shot, at, 1);
    let calls = decisions(&shot);
    match calls.as_slice() {
        [
            HostCall::Permission {
                request,
                result,
                remember: false,
            },
        ] if location => {
            assert_eq!(request, LOCATION_REQUEST);
            assert_eq!(
                *result,
                if accept {
                    PermissionResult::Accept
                } else {
                    PermissionResult::Deny
                }
            );
        }
        [HostCall::ResolveInstall(request, accepted)] if !location => {
            assert_eq!(request, EXTENSION_REQUEST);
            assert_eq!(*accepted, accept);
        }
        _ => panic!("{name} sent unexpected decisions: {calls:?}"),
    }
}
