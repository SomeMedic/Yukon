use super::home_tools::{check_picker, tap};
use super::*;
use yukon_ui::fieldkit::{Panel, Prompt, Row, SpatialItem, SpatialKind};
use yukon_ui::i18n::{self, Locale, t};

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        for theme in ["lagoon", "carbon", "canoe"] {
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
                    host.dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab::default(),
                    });
                });
                shot.cx.simulate_window_activation(shot.handle, true);
                for (width, height) in [(1200, 760), (460, 660)] {
                    let narrow = width < 500;
                    shot.cx.simulate_window_resize(
                        shot.handle,
                        gpui::size(gpui::px(width as f32), gpui::px(height as f32)),
                    );
                    shot.settle();
                    let suffix = if narrow {
                        format!("{name}-narrow")
                    } else {
                        name.clone()
                    };
                    exercise(&mut shot, &suffix, height, narrow);
                }
            }
        }
    });
}

fn gestures() -> Panel {
    let mut panel = Panel::new(format!(
        "{} {}",
        t("Hold the right mouse button and draw on a page."),
        t("The switch applies to all profiles. Assignments stay in this profile.")
    ));
    panel.rows.push(
        Row::new(t("Enabled"), t("All profiles"))
            .section()
            .button(t("Turn off"), "off"),
    );
    for (shape, label) in [
        ("←", "Back"),
        ("→", "Forward"),
        ("↑", "No action"),
        ("↓", "No action"),
        ("↑ ↓", "Reload"),
        ("↓ →", "Close Tab"),
        ("← ↑", "Reopen Closed Tab"),
        ("→ ↑", "New Tab"),
        ("↑ ←", "Previous Tab"),
        ("↑ →", "Next Tab"),
        ("← ↓", "No action"),
        ("→ ↓", "No action"),
        ("↓ ←", "No action"),
        ("↓ ↑", "No action"),
        ("← →", "No action"),
        ("→ ←", "No action"),
    ] {
        panel
            .rows
            .push(Row::new(shape, t(label)).button(t("Change"), "edit:l"));
    }
    panel
}

fn actions() -> Panel {
    let mut panel = Panel::new(t("Choose an action for this gesture."));
    panel
        .rows
        .push(Row::new("←", t("Back")).section().button(t("Back"), ""));
    panel.rows.push(Row::new(t("Back"), t("Selected")));
    for choice in [
        "Forward",
        "Reload",
        "Close Tab",
        "Reopen Closed Tab",
        "New Tab",
        "Previous Tab",
        "Next Tab",
        "No action",
    ] {
        panel
            .rows
            .push(Row::new(t(choice), "").button(t("Select"), "set:l:forward"));
    }
    panel
}

fn map() -> Panel {
    use SpatialKind::{Document, Note, Tab};
    let cards = [
        (Tab, "Клуэйн · Пешие маршруты", "parks.example.org"),
        (Tab, "Прогноз погоды", "weather.example.org"),
        (Tab, "Перевал Чилкут", "trails.example.org"),
        (Tab, "Доусон на карте", "maps.example.org"),
        (Tab, "Дорога на Аляску", "routes.example.org"),
        (Tab, "Ночлег в Уайтхорсе", "inn.example.org"),
        (Document, "Путеводитель по Юкону.pdf", "Файл"),
        (Document, "Расписание парома", "Снимок · ferry.example.org"),
        (Document, "Расходы в пути", "docs.example.org"),
        (Note, "Взять карты и компас", "parks.example.org"),
        (Note, "Встреча на причале в семь утра", "ferry.example.org"),
        (Note, "Пополнить запасы в Доусоне", "routes.example.org"),
    ];
    let spatial = cards
        .into_iter()
        .enumerate()
        .map(|(i, (kind, title, detail))| SpatialItem {
            kind,
            title: title.into(),
            detail: detail.into(),
            action: format!("tab:{i}"),
        })
        .collect();
    Panel {
        spatial,
        ..Default::default()
    }
}

fn exercise(shot: &mut Shot, name: &str, height: u32, narrow: bool) {
    tap(shot, "ntp-tools");
    tap(shot, "tools-category:5");
    check_picker(shot, !narrow, 7);
    shot.save(&format!("style-{name}"), 0, height);
    shot.host.reply_to_tool(gestures());
    tap(shot, "tools-item-4");
    shot.save(&format!("gestures-{name}"), 0, height);
    shot.host.reply_to_tool(actions());
    tap(shot, "tool-row-1-0");
    shot.save(&format!("assign-{name}"), 0, height);
    tap(shot, "tools-back");
    shot.host.reply_to_tool(Panel {
        video: Some([1000, 1000, 8000, 8000]),
        rows: vec![Row::new(t("Video in view"), "").button(t("Start watching"), "cinema:enter")],
        ..Panel::new(t(
            "Dim the page around the video and hide the browser controls. Press Esc to exit.",
        ))
    });
    tap(shot, "tools-item-5");
    shot.save(&format!("cinema-{name}"), 0, height);
    tap(shot, "tools-back");
    shot.host.reply_to_tool(map());
    tap(shot, "tools-item-6");
    assert!(drawn_now(shot, "spatial-overview").is_some());
    shot.save(&format!("atlas-{name}"), 0, height);
    tap(shot, "spatial-zoom-in");
    tap(shot, "spatial-zoom-in");
    shot.save(&format!("zoom-{name}"), 0, height);
    tap(shot, "spatial-fit");
    shot.save(&format!("fit-{name}"), 0, height);
    tap(shot, "spatial-close");
    assert!(drawn_now(shot, "spatial-overview").is_none());
    sessions(shot, name, height, narrow);
}

fn sessions(shot: &mut Shot, name: &str, height: u32, narrow: bool) {
    tap(shot, "ntp-tools");
    tap(shot, "tools-category:6");
    check_picker(shot, !narrow, 3);
    let close = drawn_now(shot, "tools-close").unwrap();
    let panel = drawn_now(shot, "tools-panel").unwrap();
    let category = drawn_now(shot, "tools-category:6").unwrap();
    assert!(
        close.right() <= panel.right() && category.right() <= close.left(),
        "{category:?} and {close:?} in {panel:?}"
    );
    shot.save(&format!("sessions-{name}"), 0, height);
    let trails = "https://trails.example.org/chilkoot";
    let weather = "https://weather.example.org/dawson";
    let hike = "Перевал Чилкут";
    let forecast = "Погода в Доусоне";
    shot.host.reply_to_tool(Panel {
        prompt: Some(Prompt {
            placeholder: t("HH:MM or YYYY-MM-DD HH:MM").into(),
            value: "16:30".into(),
            submit: "custom:2".into(),
            button: t("Review").into(),
        }),
        rows: vec![
            Row::new(t("Return time"), "2")
                .button(t("Tonight at 18:00"), "evening:2")
                .button(t("Tomorrow at 09:00"), "tomorrow:2"),
            Row::new(t("Selected tabs"), "").button(t("Back"), "select:2:0"),
            Row::new(hike, trails),
            Row::new(forecast, weather),
        ],
        ..Panel::new(t(
            "Use local time. If you change time zones, the return instant stays the same.",
        ))
    });
    tap(shot, "tools-item-0");
    assert!(drawn_now(shot, "tools-prompt").is_some());
    shot.save(&format!("snooze-{name}"), 0, height);
    tap(shot, "tools-back");
    shot.host.reply_to_tool(Panel {
        rows: vec![
            Row::new(t("Open pairs"), "").section(),
            Row::new("Маршрут и погода", "trails.example.org · weather.example.org · 60% / 40%")
                .button(t("Save pair"), "capture:1"),
            Row::new(t("Saved pairs"), "").section(),
            Row::new("Карта и расписание", "maps.example.org · ferry.example.org · 50% / 50%")
                .button(t("Open pair"), "open:1").button(t("Edit"), "edit:1"),
        ],
        ..Panel::new(t("Save two pages from a split view. Opening a pair reuses tabs and keeps your other pages open."))
    });
    tap(shot, "tools-item-1");
    assert!(drawn_now(shot, "tools-prompt").is_none());
    shot.save(&format!("pairs-{name}"), 0, height);
    tap(shot, "tools-back");
    let note = "Забрать карты в центре для посетителей";
    shot.host.reply_to_tool(Panel {
        prompt: Some(Prompt {
            placeholder: t("Collection name").into(),
            value: "Поездка в Юкон".into(),
            submit: "save:1".into(),
            button: t("Save collection").into(),
        }),
        rows: vec![
            Row::new(
                i18n::tf(
                    "Links: {pages} · Notes: {notes}",
                    &[("pages", "2"), ("notes", "1")],
                ),
                t("Saved collections keep local copies of selected links and notes."),
            )
            .section()
            .button(t("Preview links"), "links:1")
            .button(t("Preview Markdown"), "markdown:1")
            .button(t("New collection"), "new:1"),
            Row::new(hike, trails).button(t("Remove"), "remove:1:0"),
            Row::new(forecast, weather).button(t("Remove"), "remove:1:1"),
            Row::new(note, "trails.example.org").button(t("Remove"), "remove:1:2"),
        ],
        ..Panel::new(t(
            "The link list omits notes. Markdown includes the notes you select.",
        ))
    });
    tap(shot, "tools-item-2");
    assert!(drawn_now(shot, "tools-prompt").is_some());
    shot.save(&format!("collections-{name}"), 0, height);
    shot.host.reply_to_tool(Panel {
        rows: vec![
            Row::new(
                "",
                format!("- [{hike}](<{trails}>)\n- [{forecast}](<{weather}>)\n\n> {note}"),
            )
            .section()
            .button(t("Copy text"), "copy:1")
            .button(t("Edit collection"), "edit:1"),
        ],
        ..Panel::new(t("Check the exact text before copying."))
    });
    tap(shot, "tool-row-0-1");
    assert!(drawn_now(shot, "tools-prompt").is_none());
    shot.save(&format!("preview-{name}"), 0, height);
    tap(shot, "tools-close");
}
