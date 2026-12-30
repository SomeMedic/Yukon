use super::*;
use yukon_ui::fieldkit::{ShelfSnapshot, ShelfValue};
use yukon_ui::i18n::{self, Locale};

fn loaded(folded: bool) -> ShelfSnapshot {
    let items = (0..ShelfSnapshot::LIMIT)
        .map(|n| {
            let item = if n % 2 == 0 {
                ShelfValue::Link(format!("https://parks.example.org/klua/ne/route-{n}"))
            } else {
                ShelfValue::Text("Озёра и перевалы Юкона. ".repeat(n + 1))
            };
            (n as u64, Arc::new(item))
        })
        .collect();
    ShelfSnapshot {
        visible: true,
        session: 11,
        folded,
        items,
        message: None,
    }
}

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        let mut shot = Shot::open_unsettled(|host, window| {
            host.enable_browser_themes();
            host.set_shelf(loaded(false));
            host.dispatch(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: Some("https://parks.example.org/".into()),
                    ..Default::default()
                },
            });
        });
        for (width, height) in [(1200., 760.), (460., 660.)] {
            shot.cx
                .simulate_window_resize(shot.handle, gpui::size(gpui::px(width), gpui::px(height)));
            shot.settle();
            for theme in ["carbon", "canoe", "lagoon"] {
                let mut expanded = None;
                for folded in [false, true] {
                    shot.host.set_shelf(loaded(folded));
                    shot.act(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("browserTheme", theme)
                            .set("language", "ru")
                            .set("appearance", if folded { "light" } else { "dark" }),
                        from_sync: false,
                    });
                    let shelf = bounds_of(&mut shot, "drop-shelf");
                    assert!(shelf.top() >= gpui::px(0.) && shelf.bottom() <= gpui::px(height));
                    assert!(shelf.left() >= gpui::px(0.) && shelf.right() <= gpui::px(width));
                    if let Some(full) = expanded {
                        assert!(shelf.size.height < full);
                    } else {
                        expanded = Some(shelf.size.height);
                    }
                    if theme == "canoe" {
                        shot.save(&format!("drop-shelf-{width}-{folded}"), 0, height as u32);
                    }
                }
            }
        }
        shot.act(Action::NewTab {
            window: shot.window.clone(),
            tab: NewTab::default(),
        });
        assert!(drawn(&mut shot, "drop-shelf").is_none());
    });
}
