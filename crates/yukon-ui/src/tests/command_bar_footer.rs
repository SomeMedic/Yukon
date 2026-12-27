use yukon_state::Action;
use yukon_state::settings::SettingsPatch;
use gpui::{Bounds, Pixels, TestAppContext};

use yukon_theme::BrowserTheme::{self, Carbon, Canoe, Lagoon};
use yukon_theme::layout::search::{self, SearchLayout};
use crate::scale::px;
use crate::popovers::context_menu::MenuEntry;

use super::support::{Browser, settle};
use crate::host::UiHost as _;

fn open(cx: &mut TestAppContext, style: &str) -> Browser {
    let browser = Browser::open(cx);
    browser.act(
        cx,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set("interfaceStyle", style),
            from_sync: false,
        },
    );
    browser.redraw(cx);
    browser
}

fn show_new_tab_bar(browser: &Browser, cx: &mut TestAppContext) {
    let outcome = browser
        .host
        .store()
        .dispatch(Action::NewTab {
            window: browser.window.clone(),
            tab: yukon_state::NewTab::default(),
        })
        .expect("a blank tab");
    cx.run_until_parked();
    browser.act(
        cx,
        Action::ActivateTab {
            tab: outcome.tab.expect("a tab id"),
        },
    );
    settle(browser, cx);
}

fn show_command_panel(browser: &Browser, cx: &mut TestAppContext) {
    browser.new_tab(cx, "https://news.example/story");
    settle(browser, cx);
    browser.keys(cx, "cmd-l");
    settle(browser, cx);
}

fn footer_controls(browser: &Browser, cx: &mut TestAppContext, label: &str) -> [Bounds<Pixels>; 3] {
    [
        &["command-add"][..],
        &["command-mic", "ntp-mic"],
        &["command-go"],
    ]
    .map(|ids| {
        ids.iter()
            .find_map(|id| browser.bounds(cx, id))
            .unwrap_or_else(|| panic!("{label}: one of {ids:?} is drawn"))
    })
}

fn assert_even_footer(label: &str, bar: Bounds<Pixels>, controls: [Bounds<Pixels>; 3]) {
    let [add, mic, go] = controls;
    let heights = controls.map(|control| f32::from(control.size.height));
    assert_eq!(heights, [f32::from(crate::scale::px(32.)); 3], "{label}");
    assert!(
        (f32::from(mic.size.width) - heights[0]).abs() < 0.01,
        "{label}: the mic is a circle as tall as its neighbours, got {mic:?}"
    );
    let left = f32::from(add.left() - bar.left());
    let right = f32::from(bar.right() - go.right());
    let bottom = f32::from(bar.bottom() - add.bottom());
    assert!(
        (left - right).abs() <= 0.5 && (left - bottom).abs() <= 0.5,
        "{label}: the footer sits the same distance from the left, right and bottom edges, got {left} / {right} / {bottom}"
    );
}

#[gpui::test]
fn the_command_bar_footer_is_evenly_inset_with_matching_controls(cx: &mut TestAppContext) {
    for style in ["glass", "classic"] {
        let browser = open(cx, style);
        show_new_tab_bar(&browser, cx);
        let label = format!("{style} new tab bar");
        let bar = browser
            .bounds(cx, "command-panel")
            .or_else(|| browser.bounds(cx, "ntp-bar"))
            .unwrap_or_else(|| panic!("{label}: the bar is drawn"));
        assert_even_footer(&label, bar, footer_controls(&browser, cx, &label));

        let browser = open(cx, style);
        show_command_panel(&browser, cx);
        let label = format!("{style} command panel");
        let bar = browser
            .bounds(cx, "command-panel")
            .unwrap_or_else(|| panic!("{label}: the panel is drawn"));
        assert_even_footer(&label, bar, footer_controls(&browser, cx, &label));
    }
}

#[gpui::test]
fn compact_new_tab_collapses_back_to_the_search_field(cx: &mut TestAppContext) {
    let browser = open(cx, "classic");
    let pinned = browser.new_tab(cx, "https://pinned.example");
    browser.set_pin(cx, &pinned, Some(yukon_state::model::TabPin::Row));
    browser.new_tab(cx, "https://active.example");
    browser.patch(
        cx,
        SettingsPatch::new()
            .set("newTabOpens", "commandBar")
            .set("newTabCommandBar", "compact"),
    );
    browser.keys(cx, "cmd-t");
    let field_only = browser.drawn(cx, "command-panel");
    assert!(browser.bounds(cx, "command-field").is_some());
    assert!(browser.bounds(cx, "command-go").is_none());
    assert!(browser.bounds(cx, "command-suggestions-viewport").is_none());

    browser.typed(cx, "pinned.example");
    assert!(browser.bounds(cx, "command-go").is_some());
    assert!(browser.bounds(cx, "command-suggestions-viewport").is_some());
    browser.keys(cx, "cmd-a backspace");
    assert_eq!(browser.drawn(cx, "command-panel"), field_only);

    browser.patch(cx, SettingsPatch::new().set("commandBarShowPinned", true));
    assert!(browser.bounds(cx, "command-suggestions-viewport").is_some());
    assert!(browser.bounds(cx, "command-go").is_none());
    browser.patch(cx, SettingsPatch::new().set("commandBarShowPinned", false));
    assert_eq!(browser.drawn(cx, "command-panel"), field_only);
    assert!(browser.bounds(cx, "command-suggestions-viewport").is_none());
}

#[gpui::test]
fn compact_new_tab_tracks_the_page_with_either_sidebar_side(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let browser = open(cx, "classic");
    browser.new_tab(cx, "https://active.example");
    cx.simulate_window_resize(
        browser.handle.into(),
        gpui::size(gpui::px(1380.), gpui::px(850.)),
    );
    for (side, docked) in [("left", true), ("right", true), ("right", false)] {
        browser.patch(
            cx,
            SettingsPatch::new()
                .set("newTabOpens", "commandBar")
                .set("newTabCommandBar", "expanded")
                .set("sidebarSide", side),
        );
        if browser.state().sidebar_shown(browser.window.as_str()) != docked {
            browser.act(
                cx,
                Action::ToggleSidebar {
                    window: browser.window.clone(),
                },
            );
        }
        crate::sidebar::motion_clock::advance(std::time::Duration::from_secs(1));
        browser.redraw(cx);
        let layout = browser.view(cx, |view| view.chrome_layout().unwrap());
        assert_eq!(layout.sidebar.is_some(), docked);
        browser.keys(cx, "cmd-t");
        let expanded = browser.drawn(cx, "command-panel");
        let stable = crate::omnibox::frame::centred_frame(layout.card, layout.width);
        assert_eq!(expanded.left(), crate::scale::px(stable.left));
        browser.keys(cx, "escape");

        browser.patch(cx, SettingsPatch::new().set("newTabCommandBar", "compact"));
        browser.keys(cx, "cmd-t");
        let compact = browser.drawn(cx, "command-panel");
        let page_center = crate::scale::px(layout.card.x + layout.card.w / 2.);
        assert!((compact.center().x - page_center).abs() <= gpui::px(0.5));
        assert_eq!(compact.top(), expanded.top());
        assert_eq!(compact.size.width, expanded.size.width);
        browser.typed(cx, "example");
        let searching = browser.drawn(cx, "command-panel");
        assert_eq!(searching.origin, compact.origin);
        browser.keys(cx, "escape");
    }
}

fn open_theme(cx: &mut TestAppContext, theme: BrowserTheme) -> Browser {
    let browser = Browser::open_themed(cx);
    browser.patch(
        cx,
        SettingsPatch::new().set("browserTheme", theme.name().to_ascii_lowercase()),
    );
    cx.simulate_window_resize(
        browser.handle.into(),
        gpui::size(gpui::px(1360.), gpui::px(852.)),
    );
    browser.redraw(cx);
    browser
}

#[gpui::test]
fn themed_search_preserves_new_tab_and_address_bar_actions(cx: &mut TestAppContext) {
    let _platform = super::support::DrawnPlatform::on(cx, yukon_state::platform::Platform::Mac);
    for theme in BrowserTheme::ALL {
        let browser = open_theme(cx, theme);
        show_new_tab_bar(&browser, cx);
        let home = browser.drawn(cx, "command-panel");
        let field = browser.drawn(cx, "command-field");
        assert!(home.contains(&field.center()));
        assert_eq!(browser.bounds(cx, "ntp-mic").is_some(), theme == Lagoon);
        assert_eq!(browser.bounds(cx, "command-go").is_some(), theme == Canoe);
        assert!(browser.bounds(cx, "command-suggestions-viewport").is_none());

        show_command_panel(&browser, cx);
        browser.typed(cx, "yukon search");
        settle(&browser, cx);
        let bar = browser.drawn(cx, "command-panel");
        assert_eq!(bar.size.width, px(SearchLayout::of(theme).width));
        let field = browser.drawn(cx, "command-field");
        let rows = browser.drawn(cx, "command-suggestions-viewport");
        let primary = browser.drawn(cx, "suggestion-0");
        let leading = browser.drawn(cx, "command-leading-icon");
        let icon = browser.drawn(cx, "suggestion-icon-0");
        let title = browser.drawn(cx, "suggestion-title-0");
        assert_eq!(primary.size.height, px(SearchLayout::of(theme).row));
        assert!((icon.center().x - leading.center().x - px(4.)).abs() <= px(1.));
        assert!((title.left() - field.left() - px(5.)).abs() <= px(1.));
        let actions = browser.drawn(cx, "command-add");
        assert!(bar.contains(&actions.center()));
        assert!(rows.contains(&primary.center()));
        assert_eq!(field.center().y > rows.center().y, theme == Canoe);
        assert_eq!(browser.bounds(cx, "command-mic").is_some(), theme == Lagoon);
        assert_eq!(browser.bounds(cx, "command-go").is_some(), theme != Lagoon);
        match theme {
            Lagoon => {
                let microphone = browser.drawn(cx, "command-mic");
                assert!((actions.center().y - microphone.center().y).abs() <= px(1.));
                assert!(actions.center().y > rows.bottom());
            }
            Carbon => assert!(browser.drawn(cx, "command-go").center().y > rows.bottom()),
            Canoe => {
                let go = browser.drawn(cx, "command-go");
                assert_eq!(go.size.width, px(search::BUTTON));
                assert!((go.center().y - field.center().y).abs() <= px(1.));
            }
        }
        let entries = crate::omnibox::view::add_menu_entries(&browser.state(), &browser.window);
        for key in ["files", "dictation", "search-engine"] {
            assert!(
                entries.iter().any(
                    |entry| matches!(entry, MenuEntry::Item(item) if item.key.as_ref() == key)
                )
            );
        }
        assert!(
            entries.iter().any(
                |entry| matches!(entry, MenuEntry::Item(item) if item.key.starts_with("tab:"))
            )
        );
        browser.keys(cx, "enter");
        assert!(!browser.view(cx, |view| view.panel.is_open()));
    }
}

#[gpui::test]
fn compact_search_stays_anchored_when_results_arrive(cx: &mut TestAppContext) {
    let _platform = super::support::DrawnPlatform::on(cx, yukon_state::platform::Platform::Mac);
    for theme in BrowserTheme::ALL {
        let browser = open_theme(cx, theme);
        browser.new_tab(cx, "https://active.example");
        for (side, width) in [("left", 1360.), ("right", 724.)] {
            cx.simulate_window_resize(
                browser.handle.into(),
                gpui::size(gpui::px(width), gpui::px(852.)),
            );
            browser.patch(
                cx,
                SettingsPatch::new()
                    .set("newTabOpens", "commandBar")
                    .set("newTabCommandBar", "compact")
                    .set("sidebarSide", side),
            );
            browser.keys(cx, "cmd-t");
            let compact = browser.drawn(cx, "command-panel");
            browser.typed(cx, "example");
            settle(&browser, cx);
            let searching = browser.drawn(cx, "command-panel");
            assert_eq!(searching.left(), compact.left());
            assert_eq!(searching.size.width, compact.size.width);
            assert!(searching.size.height > compact.size.height);
            match theme {
                Lagoon => assert_eq!(searching.top(), compact.top()),
                Carbon => assert!((searching.center().y - compact.center().y).abs() <= px(1.)),
                Canoe => assert_eq!(searching.bottom(), compact.bottom()),
            }
            browser.keys(cx, "escape");
        }
    }
}

#[gpui::test]
fn canoe_keyboard_navigation_follows_visual_order_in_short_windows(cx: &mut TestAppContext) {
    let _platform = super::support::DrawnPlatform::on(cx, yukon_state::platform::Platform::Mac);
    let browser = open_theme(cx, Canoe);
    for index in 0..10 {
        browser.new_tab(cx, &format!("https://sample-{index}.example/"));
    }
    cx.simulate_window_resize(
        browser.handle.into(),
        gpui::size(gpui::px(724.), gpui::px(330.)),
    );
    browser.keys(cx, "cmd-l");
    browser.typed(cx, "sample");
    settle(&browser, cx);
    let count = browser.view(cx, |view| view.panel.result.items.len());
    assert!(count >= 5);
    let anchor = browser.drawn(cx, "command-panel").bottom();
    for (key, expected) in [
        ("", 0),
        ("up", count - 1),
        ("pageup", 1),
        ("down", 2),
        ("pagedown", 0),
    ] {
        if !key.is_empty() {
            browser.keys(cx, key);
        }
        browser.redraw(cx);
        assert_eq!(browser.drawn(cx, "command-panel").bottom(), anchor);
        assert_eq!(
            browser.view(cx, |view| view.panel.selected_index()),
            expected
        );
        let rows = browser.drawn(cx, "command-suggestions-viewport");
        let row = browser.update(cx, |_, window, _| {
            window
                .debug_bounds(&format!("suggestion-{expected}"))
                .expect("selected row")
        });
        assert!(
            rows.contains(&row.center()),
            "key={key:?}, rows={rows:?}, row={row:?}"
        );
    }
}
