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

fn tap(shot: &mut Shot, name: &str) {
    let at = bounds_of(shot, name).center();
    click(shot, at, 1);
    shot.settle();
}

fn exercise_stack(shot: &mut Shot, name: &str) {
    use yukon_ui::fieldkit::{Card, Panel, Row};
    use yukon_ui::i18n::t;
    let mut panel = Panel::new(t(
        "Choose tabs to stack. Scroll over the cards to flip through them.",
    ));
    for (n, title) in [
        "Маршрут через перевал Чилкут",
        "Долина реки Юкон",
        "Очень длинный заголовок ".repeat(12).as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        let site = format!("river-{n}.example.org");
        panel.cards.push(Card {
            title: title.into(),
            site: site.clone(),
            action: format!("view:{n}"),
            remove: format!("remove:{n}"),
        });
        panel
            .rows
            .push(Row::new(title, site).button(t("Remove from stack"), format!("remove:{n}")));
    }
    panel
        .rows
        .insert(0, Row::default().button(t("Unstack all"), "clear"));
    shot.host.reply_to_tool(panel);
    tap(shot, "tools-item-1");
    let at = bounds_of(shot, "stack-card-0").center();
    shot.save(name, 0, if name.ends_with("narrow") { 660 } else { 760 });
    input::mouse(
        shot,
        PlatformInput::Scroll(gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Lines(gpui::point(0., -1.)),
            ..Default::default()
        }),
    );
    shot.settle();
    assert!(bounds_of(shot, "stack-card-1").contains(&at));
    tap(shot, "stack-next");
    let card = bounds_of(shot, "stack-card-2");
    let list = bounds_of(shot, "tools-list");
    assert!(card.left() >= list.left() && card.right() <= list.right() + gpui::px(1.));
    tap(shot, "stack-prev");
    shot.host.reply_to_tool(Panel::default());
    tap(shot, "stack-card-1");
    assert_eq!(shot.host.last_tool_action().as_deref(), Some("view:1"));
    tap(shot, "tools-back");
    assert!(drawn_now(shot, "tools-item-1").is_some());
}

fn exercise_actions(shot: &mut Shot, name: &str, height: u32) {
    use yukon_ui::fieldkit::{Panel, Row};
    use yukon_ui::i18n::t;

    let mut benches = Panel::new(t(
        "Save web pages from every window in this profile. Private pages and sensitive links are excluded.",
    ));
    benches.rows.push(
        Row::new(
            "Экспедиция на Юкон",
            format!(
                "{} 2  ·  {} 8  ·  26.12.2026  09:41",
                t("Windows"),
                t("Tabs")
            ),
        )
        .button(t("Preview"), "show")
        .button(t("Restore windows"), "open")
        .button(t("Delete"), "remove"),
    );
    let mut branch = Panel::new(t(
        "Start from a copy. The original stays open. Links opened from the copy join this temporary branch.",
    ));
    branch.rows.push(
        Row::new(
            "Маршрут по реке Юкон",
            i18n::tf(
                "Open tabs: {tabs} · Unique pages: {pages}",
                &[("tabs", "3"), ("pages", "8")],
            ),
        )
        .button(t("Save to bookmarks"), "save")
        .button(t("Close branch"), "close")
        .button(t("Review branch"), "review"),
    );
    branch
        .rows
        .push(Row::new("Карта перевалов", "map.example.org").button(t("Start branch"), "start"));
    let mut scroll = Panel::new(t(
        "Link an existing split or choose two tabs in this window. Scroll either page to move both.",
    ));
    scroll.rows.push(
        Row::new(
            "Летний маршрут ↔ Зимний маршрут",
            "parks.example.org · trails.example.org",
        )
        .button(t("Unlink scrolling"), "stop"),
    );
    scroll.rows.push(
        Row::new("Карта перевалов", "map.example.org").button(t("Choose first page"), "choose"),
    );
    let mut accounts = Panel::new(t(
        "New account starts a separate temporary session. Another tab uses the selected login. Closing its last tab clears the session. Pop-ups and downloads are blocked.",
    ));
    for (badge, count) in [("🔵 #1", 2), ("🟢 #2", 1)] {
        accounts.rows.push(
            Row::new(
                format!("{badge} · example.org"),
                format!("{} · {count}", t("Open tabs")),
            )
            .button(t("Show tab"), "show")
            .button(t("Another tab"), "reuse")
            .button(t("New account"), "new"),
        );
    }
    for (panel, index, kind) in [
        (benches, 2, "benches"),
        (branch, 3, "branch"),
        (scroll, 5, "scroll"),
        (accounts, 6, "accounts"),
    ] {
        shot.host.reply_to_tool(panel);
        tap(shot, &format!("tools-item-{index}"));
        let list = bounds_of(shot, "tools-list");
        let first = bounds_of(shot, "tools-row-0");
        let pixel = gpui::px(1.);
        assert!(
            first.left() >= list.left() && first.right() <= list.right() + pixel,
            "{kind}"
        );
        assert!(
            first.top() >= list.top() && first.bottom() <= list.bottom() + pixel,
            "{kind} {first:?} in {list:?}"
        );
        shot.save(&format!("{kind}-{name}"), 0, height);
        tap(shot, "tools-back");
    }
}

fn exercise_panels(shot: &mut Shot, name: &str, height: u32) {
    use yukon_ui::fieldkit::{Panel, Row};
    use yukon_ui::i18n::t;
    exercise_actions(shot, name, height);
    exercise_stack(shot, &format!("stack-{name}"));
    let mut islands = Panel::new(t(
        "Tabs from the same site or opened from one another share an island. Sidebar groups stay unchanged.",
    ));
    islands.rows.push(
        Row::new(
            "parks.example.org",
            format!("{} · {} 2", t("Same site"), t("Tabs")),
        )
        .section()
        .button(t("Split island"), "split"),
    );
    let mut shelf = Panel::new(t(
        "Park a background tab to free memory. Restoring it reloads the page.",
    ));
    shelf.rows.push(Row::new(t("Parked tabs"), "2").section());
    for (i, title) in ["Национальный парк Клуэйн", "Пешие маршруты у озера Кэтлин"]
        .into_iter()
        .enumerate()
    {
        let url = format!("https://parks.example.org/trails/{i}");
        islands.rows.push(
            Row::new(title, &url)
                .depth(1)
                .button(t("Show tab"), "show")
                .button(t("Detach from island"), "detach"),
        );
        shelf.rows.push(
            Row::new(title, url)
                .parked()
                .button(t("Restore"), "restore"),
        );
    }
    shelf
        .rows
        .push(Row::new(t("Available to park"), "1").section());
    shelf
        .rows
        .push(Row::new("Карта перевалов", "https://map.example.org").button(t("Park"), "park"));
    for (panel, index, kind) in [(islands, 0, "islands"), (shelf, 4, "parking")] {
        shot.host.reply_to_tool(panel);
        tap(shot, &format!("tools-item-{index}"));
        let list = bounds_of(shot, "tools-list");
        let section = bounds_of(shot, "tools-row-0");
        let item = bounds_of(shot, "tools-row-1");
        assert!(item.top() > section.bottom());
        assert_eq!(item.left() > section.left(), index == 0);
        assert!(item.right() <= list.right() + gpui::px(1.));
        assert!(list.top() >= gpui::px(0.));
        shot.save(&format!("{kind}-{name}"), 0, height);
        tap(shot, "tools-back");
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
                let at = bounds_of(&mut shot, "tools-category:1").center();
                click(&mut shot, at, 1);
                shot.settle();
                check_picker(&mut shot, true);
                shot.save(&format!("windows-{theme}-{mode}"), 0, 760);
                exercise_panels(&mut shot, &format!("{theme}-{mode}"), 760);
                shot.cx.simulate_window_resize(
                    shot.handle,
                    gpui::size(gpui::px(460.), gpui::px(660.)),
                );
                shot.settle();
                let bounds = bounds_of(&mut shot, "tools-panel");
                assert!(bounds.left() >= gpui::px(0.) && bounds.right() <= gpui::px(460.));
                assert!(bounds.top() >= gpui::px(0.) && bounds.bottom() <= gpui::px(660.));
                check_picker(&mut shot, false);
                shot.save(&format!("windows-{theme}-{mode}-narrow"), 0, 660);
                exercise_panels(&mut shot, &format!("{theme}-{mode}-narrow"), 660);
                let at = bounds_of(&mut shot, "tools-category:0").center();
                click(&mut shot, at, 1);
                shot.settle();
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
