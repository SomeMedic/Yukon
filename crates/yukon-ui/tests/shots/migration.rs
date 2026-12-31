use super::*;
use yukon_ui::host_data::{ImportBrowser, ImportBrowserProfile, ImportTarget, StageState};
use yukon_ui::i18n::{self, Locale};
use yukon_ui::import::{DONE_DELAY, ImportWindowView};

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        for (theme, mode, partial) in [
            ("lagoon", "light", false),
            ("carbon", "dark", true),
            ("canoe", "dark", false),
        ] {
            let mut cx = headless();
            let host = MockUiHost::fresh();
            host.enable_browser_themes();
            let window = host
                .open_window(WindowKind::Main, Some("https://example.test/"))
                .unwrap();
            host.dispatch(Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("language", "ru")
                    .set("appearance", mode)
                    .set("browserTheme", theme),
                from_sync: false,
            });
            host.set_import_browsers(Some(vec![ImportBrowser {
                id: "vivaldi".into(),
                name: "Vivaldi".into(),
                profiles: vec![ImportBrowserProfile {
                    id: "Default".into(),
                    name: "Personal".into(),
                    path: "/browsers/vivaldi".into(),
                    is_default: true,
                    ..Default::default()
                }],
                kinds: ["bookmarks", "history", "tabs", "cookies", "passwords"]
                    .map(str::to_owned)
                    .to_vec(),
                ..Default::default()
            }]));
            let shared: Arc<dyn UiHost> = host.clone();
            let handle = cx
                .update(|cx| yukon_ui::open_import_window(shared, cx))
                .unwrap();
            let mut shot = Shot::of(cx, host.clone(), WindowId::new("import"), handle);
            shot.settle();
            let start = |shot: &mut Shot| {
                shot.cx
                    .update_window(handle, |view, window, cx| {
                        view.downcast::<ImportWindowView>()
                            .unwrap()
                            .update(cx, |view, cx| {
                                view.handle_command("import:start", window, cx);
                            })
                    })
                    .unwrap();
                shot.cx.run_until_parked();
            };
            start(&mut shot);
            if host.import_progress().is_none() {
                start(&mut shot);
            }
            let mut progress = host.import_progress().unwrap();
            let state = host.store().snapshot();
            let tab = state.active_tab(window.as_str()).unwrap();
            progress.session.windows = 3;
            progress.session.reused = 12;
            progress.session.omitted = 2;
            progress.session.resume = Some(ImportTarget {
                profile: tab.profile_id.clone(),
                window,
                tab: tab.id.clone(),
            });
            for stage in &mut progress.stages {
                stage.state = if partial && stage.key == "cookies" {
                    StageState::Failed("Unavailable".into())
                } else {
                    StageState::Done
                };
                stage.done = match stage.key.as_str() {
                    "bookmarks" => 56,
                    "history" => 2115,
                    "tabs" => 24,
                    "passwords" => 43,
                    _ if partial => 0,
                    _ => 86,
                };
            }
            progress.finished = true;
            host.set_import_progress(Some(progress));
            shot.cx.run_until_parked();
            shot.cx.advance_clock(DONE_DELAY * 2);
            shot.settle();
            assert!(shot.cx.update(|cx| {
                handle
                    .downcast::<ImportWindowView>()
                    .unwrap()
                    .read(cx)
                    .unwrap()
                    .showing_done()
            }));
            shot.save(&format!("migration-{theme}-{mode}"), 0, 600);
        }
    })
}
