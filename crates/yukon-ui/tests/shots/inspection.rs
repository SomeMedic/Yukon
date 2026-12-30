use super::development::{request, save, trail_page};
use super::home_tools::{check_picker, tap};
use super::*;
use yukon_ui::fieldkit::{Panel, Prompt, Row};
use yukon_ui::host_data::ExtensionItem;
use yukon_ui::i18n::{self, Locale, t};

const PAGE: &str = "https://kluane.example.org/trails/kathleen";

pub(super) fn shoot() {
    i18n::with_locale(Locale::Russian, || {
        let desktop = page_image(1200, 750);
        let mobile = page_image(390, 844);
        for theme in ["canoe", "carbon", "lagoon"] {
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
                    let state = host.store().snapshot();
                    let first = state.active_tab(window.as_str()).unwrap();
                    host.dispatch(Action::UpdatePage {
                        tab: first.id.clone(),
                        update: yukon_state::actions::PageUpdate {
                            url: Some(PAGE.into()),
                            title: Some("Клуэйн · Пешие маршруты".into()),
                            ..Default::default()
                        },
                    });
                    host.set_extensions(vec![ExtensionItem {
                        id: "reader".into(),
                        name: "Reader".into(),
                        enabled: true,
                        has_action: true,
                        action_enabled: true,
                        ..Default::default()
                    }]);
                });
                for (width, height, suffix, image) in
                    [(1200., 760, "", &desktop), (460., 660, "-narrow", &mobile)]
                {
                    shot.host
                        .stage(|data| data.frozen_picture = Some(Arc::clone(image)));
                    shot.cx.simulate_window_resize(
                        shot.handle,
                        gpui::size(gpui::px(width), gpui::px(height as f32)),
                    );
                    shot.settle();
                    let name = format!("{theme}-{mode}{suffix}");
                    inspect_site(&mut shot, &name, width, height);
                }
            }
        }
    });
}

pub(super) fn page_image(width: u32, height: u32) -> Arc<gpui::Image> {
    let mut image =
        image::RgbaImage::from_raw(width, height, trail_page(width, height, true).to_vec())
            .unwrap();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes))
}

fn inspect_site(shot: &mut Shot, name: &str, width: f32, height: u32) {
    let state = shot.host.store().snapshot();
    let initial = state.active_tab(shot.window.as_str()).unwrap();
    assert_eq!(initial.url, PAGE);
    assert!(drawn_now(shot, "ntp-customize").is_none());
    let tools = drawn_now(shot, "ntp-tools").expect("compass on a website");
    let extensions = drawn_now(shot, "toolbar-extensions").expect("extension menu");
    assert!(tools.left() >= gpui::px(0.) && tools.right() <= gpui::px(width));
    assert!(tools.top() >= gpui::px(0.) && tools.bottom() <= gpui::px(80.));
    assert!(extensions.top() <= tools.center().y && tools.center().y <= extensions.bottom());
    for id in [
        "toolbar-extensions",
        "toolbar-new-tab",
        "url-field",
        "url-share",
        "app-menu-button",
    ] {
        if let Some(other) = drawn_now(shot, id) {
            assert!(
                tools.right() <= other.left()
                    || other.right() <= tools.left()
                    || tools.bottom() <= other.top()
                    || other.bottom() <= tools.top(),
                "{name} compass {tools:?} overlaps {id} {other:?}"
            );
        }
    }

    tap(shot, "ntp-tools");
    for (category, label, count, panels) in [
        (
            3,
            "inspection",
            7,
            [
                (4, "json", json()),
                (5, "requests", network(false)),
                (6, "assets", network(true)),
            ],
        ),
        (
            4,
            "privacy-tools",
            6,
            [
                (0, "privacy", privacy()),
                (1, "permissions", permissions()),
                (2, "cleaner", cleaner()),
            ],
        ),
    ] {
        tap(shot, &format!("tools-category:{category}"));
        check_picker(shot, height == 760, count);
        let panel = drawn_now(shot, "tools-panel").unwrap();
        assert!(panel.top() >= tools.bottom().max(extensions.bottom()));
        let sections = drawn_now(shot, "tools-category").unwrap();
        let close = drawn_now(shot, "tools-close").unwrap();
        assert!(panel.left() <= sections.left() && sections.right() <= close.left());
        assert!(close.right() <= panel.right() && panel.right() <= gpui::px(width));
        let mut edge = sections.left();
        for index in 0..6 {
            let item = drawn_now(shot, &format!("tools-category:{index}")).unwrap();
            assert!(
                item.left() >= edge && item.right() <= close.left(),
                "{name} category {index} at {item:?} overlaps an adjacent control"
            );
            edge = item.right();
        }
        shot.save(&format!("{label}-{name}"), 0, height);
        for (index, kind, panel) in panels {
            let (button, action) = if let Some(prompt) = &panel.prompt {
                ("tools-submit", prompt.submit.clone())
            } else {
                ("tool-row-0-0", panel.rows[0].buttons[0].action.clone())
            };
            request(shot, &format!("tools-item-{index}"), "", panel);
            assert!(drawn_now(shot, "tools-panel").unwrap().top() >= tools.bottom());
            if button == "tools-submit" {
                let field = drawn_now(shot, "tools-prompt").unwrap();
                assert!(field.right() <= drawn_now(shot, button).unwrap().left());
            }
            if kind == "json" {
                let root = drawn_now(shot, "tools-row-1").unwrap();
                assert!(drawn_now(shot, "tools-row-2").unwrap().left() > root.left());
            }
            save(shot, kind, name, height);
            request(shot, button, &action, Panel::new("Готово"));
            tap(shot, "tools-back");
        }
    }
    tap(shot, "tools-close");
    assert!(drawn_now(shot, "tools-panel").is_none());
    assert_eq!(drawn_now(shot, "ntp-tools"), Some(tools));
    let state = shot.host.store().snapshot();
    let current = state.active_tab(shot.window.as_str()).unwrap();
    assert_eq!(current.id, initial.id);
    assert_eq!(current.url, PAGE);
}

fn search(placeholder: &str, button: &str, submit: &str) -> Prompt {
    Prompt {
        placeholder: placeholder.into(),
        submit: submit.into(),
        button: button.into(),
        ..Default::default()
    }
}

fn json() -> Panel {
    let mut panel = Panel::new("api.example.org · JSON");
    panel.prompt = Some(search(
        t("Search keys and values"),
        t("Search"),
        "search:42",
    ));
    panel.rows.push(
        Row::new(t("JSON nodes"), "12")
            .section()
            .button(t("Other tab"), "tabs:0")
            .button(t("Paste JSON"), "paste"),
    );
    for (id, depth, key, value) in [
        (0, 0, "$", "{ 3 }"),
        (1, 1, "\"routes\"", "[ 2 ]"),
        (2, 2, "[0]", "{ 2 }"),
        (3, 3, "\"title\"", "\"Kluane\""),
        (4, 3, "\"distance\"", "146"),
    ] {
        let mut row = Row::new(key, value).depth(depth);
        if depth < 3 {
            row = row.button(t("Collapse"), format!("toggle:42:{id}"));
        }
        panel
            .rows
            .push(row.button(t("Path"), format!("copy:42:{id}")));
    }
    panel
}

fn network(assets: bool) -> Panel {
    let (message, placeholder, summary, count) = if assets {
        (
            t("Document resources and load records. No extra requests."),
            t("Name, type or address"),
            "Ресурсы 24 · Изображения 9 · SVG 4 · Шрифты 2",
            24,
        )
    } else {
        (
            t("Page snapshot. A dash means the status is unavailable."),
            t("Address, type or status"),
            "Запросы 42 · Ошибки 1 · Загрузка 834 мс",
            42,
        )
    };
    let mut panel = Panel::new(message);
    panel.prompt = Some(search(placeholder, t("Find"), "list:1:all:0"));
    panel.rows.push(
        Row::new("kluane.example.org", summary)
            .section()
            .button(t("Refresh"), "list:1:all:0")
            .button(t("Tabs"), "tabs:0"),
    );
    let filters =
        Row::new(format!("{} · 1–8 / {count}", t("All")), "").button(t("All"), "list:1:all:0");
    if assets {
        panel.rows.extend([
            filters
                .button(t("Images"), "list:1:image:0")
                .button("SVG", "list:1:svg:0")
                .button(t("Fonts"), "list:1:font:0")
                .button(t("Other"), "list:1:other:0"),
            Row::new(
                "coast.webp",
                "Изображение · 1280 × 720 · kluane.example.org",
            )
            .button(t("Preview"), "detail:1:all:0:0:2"),
            Row::new("map.svg", "SVG · 48 × 48 · kluane.example.org")
                .button(t("Preview"), "detail:1:all:0:1:2"),
            Row::new("Summit", "Шрифт · 600 · normal").button(t("Details"), "detail:1:all:0:2:2"),
            Row::new("layout.css", "CSS · kluane.example.org")
                .button(t("Details"), "detail:1:all:0:3:2"),
        ]);
    } else {
        panel.rows.extend([
            filters
                .button(t("Errors"), "list:1:errors:0")
                .button("Fetch / XHR", "list:1:api:0")
                .button(t("≥ 1 s"), "list:1:slow:0"),
            Row::new(
                "404 · coast.webp",
                "kluane.example.org · Изображение · 91 мс",
            )
            .button(t("Details"), "detail:1:all:0:0:2")
            .parked(),
            Row::new("200 · trails", "api.example.org · Fetch · 142 мс")
                .button(t("Details"), "detail:1:all:0:1:2"),
            Row::new("— · map.js", "cdn.example.org · JavaScript · 47 мс")
                .button(t("Details"), "detail:1:all:0:2:2"),
            Row::new("200 · summit.woff2", "kluane.example.org · Шрифт · 28 мс")
                .button(t("Details"), "detail:1:all:0:3:2"),
        ]);
    }
    panel
}

fn privacy() -> Panel {
    let mut panel = Panel::new(t("Open pages only. This report keeps no request log."));
    panel.rows.push(
        Row::new(t("This tab"), "")
            .section()
            .button(t("Refresh"), "tab")
            .button(t("Whole window"), "window"),
    );
    for (title, detail, meter) in [
        (t("Blocked"), "32 / 128 · 25 %", 25),
        (t("To tracker domains"), "18 / 32 · EasyPrivacy", 56),
        (t("To ad domains"), "11 / 32 · EasyList", 34),
        (t("Third-party requests"), "28 / 48 · 58 %", 58),
    ] {
        let mut row = Row::new(title, detail);
        row.meter = Some(meter);
        panel.rows.push(row);
    }
    panel.rows.push(Row::new(
        t("How it is counted"),
        t("uBlock shows how many requests it blocked overall and to other sites. The ad and tracker counts cover only blocked requests matching bundled domain rules. They may overlap."),
    ));
    panel
}

fn permissions() -> Panel {
    let mut panel = Panel::new(t(
        "Temporary access in this window. In Chromium, other tabs on the same site may share access.",
    ));
    for (site, capability, action) in [
        ("meet.example.org", t("Camera"), "revoke:1"),
        ("meet.example.org", t("Microphone"), "revoke:2"),
        ("maps.example.org", t("Location"), "revoke:3"),
    ] {
        panel.rows.push(
            Row::new(site, format!("{capability} · {}", t("Revoke on exit")))
                .button(t("Revoke"), action),
        );
    }
    panel
}

fn cleaner() -> Panel {
    let mut panel = Panel::new(t("Tracking tags are removed when you copy a link."));
    panel.rows.extend([
        Row::new(
            "kluane.example.org",
            t("Parameter values and fragments stay hidden."),
        )
        .button(t("Open tabs"), "tabs:0"),
        Row::new(t("Removed tags"), "utm_source · utm_campaign · gclid")
            .button(t("Copy clean link"), "copy:123"),
        Row::new(
            t("Original link"),
            t("Keep all parameters, including tracking tags."),
        )
        .button(t("Copy original"), "original:123"),
    ]);
    panel
}
