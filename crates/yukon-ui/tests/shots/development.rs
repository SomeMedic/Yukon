use super::home_tools::{check_picker, tap};
use super::*;
use yukon_ui::fieldkit::{Panel, Preview, Prompt, Row};
use yukon_ui::i18n::t;

pub(super) fn galleries() -> [Panel; 2] {
    [responsive(), difference()]
}

pub(super) fn panels(shot: &mut Shot, name: &str, height: u32, results: &[Panel; 2]) {
    let grid = height == 760;
    let mut sources = Panel::new("Выделите фрагмент на странице и откройте предпросмотр.");
    sources.rows.push(Row::new(t("Open tabs"), "1").section());
    sources.rows.push(
        Row::new("Клуэйн · Пешие маршруты", "kluane.example.org")
            .button(t("Preview quote"), "preview:1"),
    );
    request(shot, "tools-item-7", "", sources);
    request(shot, "tool-row-1-0", "preview:1", citation());
    save(shot, "cite", name, height);
    request(
        shot,
        "tool-row-1-0",
        "plain:1:2",
        Panel::new(t("Quote copied with source.")),
    );
    tap(shot, "tools-back");

    tap(shot, "tools-category:3");
    check_picker(shot, grid, 7);
    shot.save(&format!("development-{name}"), 0, height);
    request(shot, "tools-item-0", "", localhost());
    save(shot, "localhost", name, height);
    request(
        shot,
        "tool-row-1-0",
        "open:5173",
        Panel::new("Вкладка открыта"),
    );
    tap(shot, "tools-back");

    request(shot, "tools-item-1", "", environments());
    let field = drawn_now(shot, "tools-prompt").unwrap();
    let button = drawn_now(shot, "tools-submit").unwrap();
    assert!(field.right() <= button.left());
    save(shot, "environments", name, height);
    tap(shot, "tools-prompt");
    shot.cx
        .update_window(shot.handle, |_, window, cx| {
            assert!(window.dispatch_keystroke(gpui::Keystroke::parse("q").unwrap(), cx));
        })
        .expect("environment editor");
    request(
        shot,
        "tools-submit",
        "save:kluane:1",
        Panel::new("Адрес сохранён"),
    );
    tap(shot, "tools-back");

    let [devices, changes] = results;
    for (index, kind, button, action, result) in [
        (2, "responsive", t("Load previews"), "load", devices),
        (3, "diff", t("Compare"), "compare", changes),
    ] {
        let mut pages = Panel::new("Выберите открытую страницу");
        pages
            .rows
            .push(Row::new("Клуэйн · Пешие маршруты", "kluane.example.org").button(button, action));
        request(shot, &format!("tools-item-{index}"), "", pages);
        request(shot, "tool-row-0-0", action, result.clone());
        check_gallery(shot);
        if kind == "responsive" {
            check_trail_buttons(shot, 3);
        }
        save(shot, kind, name, height);
        let thumbnail = drawn_now(shot, "tools-preview-0").unwrap();
        tap(shot, "tools-preview-0");
        let large = drawn_now(shot, "tools-preview-0").unwrap();
        assert!(large.size.width > thumbnail.size.width);
        assert!(drawn_now(shot, "tools-preview-all").is_some());
        assert!(drawn_now(shot, "tools-preview-1").is_none());
        if kind == "diff" {
            tap(shot, "tools-preview-prev");
            assert!(drawn_now(shot, "tools-preview-2").is_some());
        }
        if kind == "responsive" {
            check_trail_buttons(shot, 1);
        }
        shot.save(&format!("{kind}-large-{name}"), 0, height);
        if kind == "diff" {
            tap(shot, "tools-preview-next");
            assert!(drawn_now(shot, "tools-preview-0").is_some());
        }
        tap(shot, "tools-preview-all");
        check_gallery(shot);
        tap(shot, "tools-back");
        check_picker(shot, grid, 7);
    }
}

pub(super) fn request(shot: &mut Shot, selector: &str, action: &str, panel: Panel) {
    shot.host.reply_to_tool(panel);
    tap(shot, selector);
    assert_eq!(
        shot.host.last_tool_action().as_deref(),
        Some(action),
        "{selector}"
    );
    assert!(drawn_now(shot, "tools-back").is_some());
}

pub(super) fn save(shot: &mut Shot, kind: &str, name: &str, height: u32) {
    let panel = drawn_now(shot, "tools-panel").unwrap();
    let list = drawn_now(shot, "tools-list").unwrap();
    let first = drawn_now(shot, "tools-row-0").unwrap();
    let width = if height == 760 { 1200. } else { 460. };
    assert!(panel.left() >= gpui::px(0.) && panel.right() <= gpui::px(width));
    assert!(panel.top() >= gpui::px(0.) && panel.bottom() <= gpui::px(height as f32));
    assert!(first.left() >= list.left() && first.right() <= list.right() + gpui::px(1.));
    if matches!(kind, "responsive" | "diff") {
        assert!(
            first.bottom() <= list.bottom() + gpui::px(1.),
            "{kind} controls {first:?} outside {list:?}"
        );
    }
    shot.save(&format!("{kind}-{name}"), 0, height);
}

fn check_trail_buttons(shot: &mut Shot, count: usize) {
    let (screen, scale) = shot.capture();
    for index in 0..count {
        let bounds = drawn_now(shot, &format!("tools-preview-{index}")).unwrap();
        let pixels = |value: Pixels| (f32::from(value) * scale).round() as u32;
        let left = pixels(bounds.left());
        let right = pixels(bounds.right()).min(screen.width());
        let top = pixels(bounds.center().y);
        let bottom = pixels(bounds.bottom()).min(screen.height());
        let orange = (top..bottom).any(|y| {
            (left..right).any(|x| {
                let [r, g, b, _] = screen.get_pixel(x, y).0;
                r > 210 && (80..125).contains(&g) && (38..84).contains(&b)
            })
        });
        assert!(
            orange,
            "missing trail button in preview {index} at {bounds:?}"
        );
    }
}

fn check_gallery(shot: &mut Shot) {
    let list = drawn_now(shot, "tools-list").unwrap();
    assert!(drawn_now(shot, "tools-preview-all").is_none());
    let mut previous: Option<gpui::Bounds<Pixels>> = None;
    for index in 0..3 {
        let preview = drawn_now(shot, &format!("tools-preview-{index}")).unwrap();
        assert!(preview.left() >= list.left() && preview.right() <= list.right() + gpui::px(1.));
        assert!(preview.size.width > gpui::px(0.) && preview.size.height > gpui::px(0.));
        if let Some(prev) = previous {
            assert!(preview.left() > prev.right() || preview.top() > prev.bottom());
        } else {
            assert!(list.contains(&preview.center()));
        }
        previous = Some(preview);
    }
}

fn citation() -> Panel {
    let mut panel = Panel::new(t("Quote preview"));
    panel.rows.push(Row::new(
        "Клуэйн · Пешие маршруты",
        "https://kluane.example.org/trails/kathleen",
    ));
    panel.rows.push(Row::new(
        "На рассвете берег озера Кэтлин весь в тумане. Чуть выше тропа выходит к гребню, откуда видны ледники.",
        "2026-12-30 UTC"
    ).button(t("Copy quote"), "plain:1:2").button(t("Markdown"), "md:1:2"));
    panel
        .rows
        .push(Row::new(t("Open tabs"), "").button(t("Back"), ""));
    panel
}

fn localhost() -> Panel {
    let mut panel = Panel::new(t(
        "Enter a port or local address. Optionally add a project name after a space.",
    ));
    panel.rows.push(
        Row::new(t("Local projects"), "3")
            .section()
            .button(t("Refresh"), "refresh"),
    );
    panel.rows.push(
        Row::new(
            "Клуэйн",
            format!("http://localhost:5173 · {} · node", t("Port open")),
        )
        .button(t("Go to tab"), "open:5173")
        .button(t("Remove"), "forget:5173"),
    );
    panel.rows.push(
        Row::new(
            "vite · 4173",
            format!("http://127.0.0.1:4173 · {}", t("Port open")),
        )
        .button(t("Open"), "open:4173")
        .button(t("Save"), "save:4173"),
    );
    panel.rows.push(
        Row::new(
            "Карты API",
            format!("https://localhost:8443 · {}", t("No matching server found")),
        )
        .button(t("Open"), "open:8443")
        .button(t("Remove"), "forget:8443"),
    );
    panel
}

fn environments() -> Panel {
    let mut panel = Panel::new(format!("Клуэйн · {}", t("Staging")));
    panel.prompt = Some(Prompt {
        placeholder: "https://staging.example.com".into(),
        value: "https://staging.kluane.example.org".into(),
        submit: "save:kluane:1".into(),
        button: t("Save").into(),
    });
    panel.rows.push(
        Row::new(
            t("HTTPS only"),
            t("Enter a host and optional port. Omit the path, query and fragment."),
        )
        .button(t("Back"), "edit:kluane"),
    );
    panel
        .rows
        .push(Row::new(t("Open in this window"), "").section());
    for env in ["qa", "preview"] {
        panel.rows.push(
            Row::new(format!("https://{env}.kluane.example.org"), "")
                .button(t("Use address"), format!("fill:kluane:1:{env}")),
        );
    }
    panel
}

fn responsive() -> Panel {
    let mut panel = Panel::new(t("WebKit · Three isolated sessions · JavaScript off"));
    for (title, width, height) in [
        (t("Phone"), 390, 844),
        (t("Tablet"), 768, 1024),
        (t("Desktop"), 1440, 900),
    ] {
        panel.previews.push(Preview {
            title: title.into(),
            detail: format!("{width} × {height}"),
            width,
            height,
            bgra: trail_page(width, height, true),
        });
    }
    panel.rows.push(
        Row::new(
            "kluane.example.org",
            t("Each update loads the page three times."),
        )
        .button(t("Refresh"), "reload")
        .button(t("Rotate"), "rotate")
        .button(t("Other page"), "choose"),
    );
    panel
}

fn difference() -> Panel {
    let mut panel = Panel::new(t("Changed pixels appear in red with a yellow outline."));
    let (width, height) = (1440, 900);
    let before = trail_page(width, height, false);
    let after = trail_page(width, height, true);
    let mut changed = 0;
    let mut mask = Vec::with_capacity(after.len());
    let stride = width as usize * 4;
    let differs = |i: usize| (0..3).any(|c| before[i + c].abs_diff(after[i + c]) >= 12);
    for i in (0..after.len()).step_by(4) {
        let color = if differs(i) {
            changed += 1;
            [78, 40, 255, 255]
        } else if [4, 8, stride, 2 * stride]
            .into_iter()
            .any(|d| i >= d && differs(i - d) || i + d < after.len() && differs(i + d))
        {
            [56, 205, 255, 255]
        } else {
            let grey = after[i + 1] / 2;
            [grey + 34, grey + 23, grey + 16, 255]
        };
        mask.extend_from_slice(&color);
    }
    let total = width * height;
    assert!(changed > 0 && changed < total);
    let percent = format!("{:.2}", 100. * f64::from(changed) / f64::from(total)).replace('.', ",");
    for (title, detail, bgra) in [
        (
            t("Before"),
            format!("kluane.example.org · {width} × {height}"),
            before,
        ),
        (
            t("After"),
            format!("staging.kluane.example.org · {width} × {height}"),
            after,
        ),
        (
            t("Changes"),
            format!("{percent}% · {changed} / {total} px"),
            mask.into(),
        ),
    ] {
        panel.previews.push(Preview {
            title: title.into(),
            detail,
            width,
            height,
            bgra,
        });
    }
    panel.rows.push(
        Row::new(
            t("Difference threshold"),
            format!(
                "12 / 255 · {}",
                yukon_ui::i18n::tf(
                    "Yukon compares previews up to {size} pixels on the longer side.",
                    &[("size", "1600")],
                )
            ),
        )
        .button(t("All shades"), "exact")
        .button(t("Use after as baseline"), "replace")
        .section()
        .button(t("Reset"), "clear"),
    );
    panel.rows.push(
        Row::new("Клуэйн · Пешие маршруты", "staging.kluane.example.org")
            .button(t("Compare"), "compare")
            .button(t("New baseline"), "set"),
    );
    panel
}

pub(super) fn trail_page(width: u32, height: u32, updated: bool) -> Arc<[u8]> {
    let (viewport, menu, cover, title, cards) = if width < 600 {
        (
            "390 844",
            345,
            "translate(20 78) scale(.58)",
            "translate(32 396) scale(.92)",
            "translate(22 660)",
        )
    } else if width < 1000 {
        (
            "768 1024",
            711,
            "translate(36 93) scale(1.16)",
            "translate(42 706) scale(1.03)",
            "translate(434 723) scale(.88)",
        )
    } else {
        (
            "1200 750",
            1130,
            "translate(550 110)",
            "translate(70 190) scale(1.24)",
            "translate(64 628)",
        )
    };
    let (sun, accent) = if updated {
        (172, "#eb663f")
    } else {
        (402, "#0b746b")
    };
    let nav = if width < 600 {
        ""
    } else {
        r##"<path d="M168 43h65m34 0h90m34 0h52" stroke="#647970" stroke-width="8" stroke-linecap="round"/>"##
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {viewport}" preserveAspectRatio="none">
        <defs>
          <linearGradient id="sky" x2="0" y2="1"><stop stop-color="#90d5d4"/><stop offset="1" stop-color="#ffdea9"/></linearGradient>
          <clipPath id="frame"><rect width="600" height="500" rx="28"/></clipPath>
        </defs>
        <rect width="100%" height="100%" fill="#fbf8ee"/>
        <g fill="#103d39" transform="translate(30 20)">
          <path d="M0 39 22 3l9 15 11-18 25 39H52L42 22 31 39l-9-15-9 15Z"/>
        </g>
        {nav}
        <path d="M{menu} 36h22m-22 11h22" stroke="#103d39" stroke-width="4" stroke-linecap="round"/>
        <g transform="{cover}" clip-path="url(#frame)">
          <path fill="url(#sky)" d="M0 0h600v340H0z"/>
          <circle cx="{sun}" cy="120" r="73" fill="#ff985e"/>
          <path fill="#679e9b" d="M0 164 83 209 215 145 298 202 475 121 600 198v145H0z"/>
          <path fill="#376a72" d="M0 223 122 149 161 166 271 68 396 208 439 180 600 265v76H0z"/>
          <path fill="#fff9df" d="m161 166 110-98 80 90-64-41 4 25-42-20-4 18-21-3z"/>
          <path fill="#d2e8dd" d="m122 149 149-81-83 103-29 85-65-8z" opacity=".19"/>
          <path fill="#2a665d" d="M0 203Q119 207 331 316Q514 225 600 213v131H0z"/>
          <path fill="#0b413f" d="M0 258Q180 273 372 342Q495 264 600 262v107H0z"/>
          <path fill="#46b0aa" d="M0 337H600V500H0z"/>
          <path fill="none" stroke="#adf1d6" stroke-width="4" d="M152 351h178m14 12h83m-294 23h123m20 37h184m-168 36h78"/>
          <path fill="#0a3632" d="M0 337l81-47 20 48 123 26L0 393zm600-72-75 63-110 25 185 15zM0 454l128-36 252 82H0zm600-72-64 8-125 52-57 58h246z"/>
          <path fill="#0a3632" d="M14 340 48 177l31 163zm38 0 32-121 28 121zm447 2 24-114 21 114zm29 0 36-189 35 189z"/>
        </g>
        <g transform="{title}">
          <path stroke="{accent}" stroke-width="6" d="M0 0H63"/>
          <path d="M6 38v65m34-65L8 70l34 33m18-65v65h37m15-65v46q0 20 21 20t21-20V38m17 65 21-65h5l21 65m-40-18h33m24 18V38l45 65V38m61 0h-39v65h39m-39-33h33" stroke="#103d39" stroke-width="11" stroke-linejoin="round" fill="none"/>
          <path stroke="#889b8d" stroke-width="7" stroke-linecap="round" d="M4 140h300m-300 19h208"/>
          <rect y="197" width="146" height="48" rx="24" fill="{accent}"/>
          <path stroke="#fff9df" stroke-width="4" stroke-linecap="round" fill="none" d="M32 221h79m-9-9 9 9-9 9"/>
        </g>
        <g transform="{cards}">
          <rect width="340" height="96" rx="20" fill="#e1ecdd"/>
          <circle cx="47" cy="48" r="27" fill="#0b746b"/>
          <path stroke="#ffffea" stroke-width="4" fill="none" d="m31 57 11-18 7 11 5-7 9 14z"/>
          <path d="M98 39h166m-166 20h109" stroke="#627e71" stroke-width="8" stroke-linecap="round"/>
        </g>
        </svg>"##
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
    let mut image = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut image.as_mut(),
    );
    let mut pixels = image.take();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    pixels.into()
}
