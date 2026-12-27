use gpui::TestAppContext;
use yukon_state::Action;
use yukon_state::settings::SettingsPatch;

use super::support::{Browser, settle};
use crate::host::UiHost as _;

fn open(cx: &mut TestAppContext, settings: SettingsPatch) -> Browser {
    let browser = Browser::open(cx);
    browser.patch(cx, settings);
    browser.redraw(cx);
    browser
}

fn old_new_tab_bar_top(height: f32, under: f32) -> f32 {
    ((height - under) / 2.0 - 158.0).max(100.0) + 38.0 + 1.0 + under
}

#[gpui::test]
fn the_new_tab_hero_sits_where_the_old_app_puts_it_with_and_without_a_toolbar(
    cx: &mut TestAppContext,
) {
    for (label, settings, under) in [
        ("toolbar", SettingsPatch::new(), 0.0),
        (
            "address in the sidebar",
            SettingsPatch::new().set("addressBar", "sidebar"),
            41.0,
        ),
    ] {
        let browser = open(cx, settings);
        let outcome = browser
            .host
            .store()
            .dispatch(Action::NewTab {
                window: browser.window.clone(),
                tab: yukon_state::NewTab::default(),
            })
            .expect("a blank tab");
        cx.run_until_parked();
        browser.activate_tab(cx, &outcome.tab.expect("a tab id"));
        settle(&browser, cx);
        let page = browser
            .bounds(cx, "new-tab-page")
            .unwrap_or_else(|| panic!("{label}: the new tab page"));
        let hero = browser
            .bounds(cx, "ntp-bar")
            .unwrap_or_else(|| panic!("{label}: the hero box"));
        let shown = f32::from(hero.origin.y - page.origin.y);
        let expected = old_new_tab_bar_top(f32::from(page.size.height), under);
        assert!(
            (shown - expected).abs() <= 0.5,
            "{label}: the hero box sits {shown} pt into the page, the old app {expected}"
        );
    }
}

#[gpui::test]
fn the_new_tab_hero_tracks_the_selected_theme_with_and_without_a_toolbar(cx: &mut TestAppContext) {
    for (theme, y, width, height) in [
        ("lagoon", 281.0, 614.0, 62.0),
        ("carbon", 263.0, 564.0, 57.0),
        ("canoe", 176.0, 540.0, 60.0),
    ] {
        for sidebar in [false, true] {
            let mut settings = SettingsPatch::new().set("browserTheme", theme);
            if sidebar {
                settings = settings.set("addressBar", "sidebar");
            }
            let browser = Browser::open_themed(cx);
            browser.patch(cx, settings);
            cx.simulate_window_resize(
                browser.handle.into(),
                gpui::size(gpui::px(1360.), gpui::px(852.)),
            );
            let outcome = browser
                .host
                .store()
                .dispatch(Action::NewTab {
                    window: browser.window.clone(),
                    tab: yukon_state::NewTab::default(),
                })
                .expect("a blank tab");
            cx.run_until_parked();
            browser.activate_tab(cx, &outcome.tab.expect("a tab id"));
            settle(&browser, cx);
            let page = browser
                .bounds(cx, "new-tab-page")
                .expect("the new tab page");
            let hero = browser.bounds(cx, "ntp-bar").expect("the hero box");
            let offset = f32::from(hero.origin.y - page.origin.y);
            assert!(
                (offset - y).abs() <= 0.5,
                "{theme} sidebar={sidebar}: {offset} expected {y}"
            );
            assert_eq!(
                hero.size.width,
                gpui::px(width),
                "{theme} sidebar={sidebar}"
            );
            assert_eq!(
                hero.size.height,
                gpui::px(height),
                "{theme} sidebar={sidebar}"
            );
            assert!(browser.bounds(cx, "ntp-mark").is_some());
            assert_eq!(browser.bounds(cx, "ntp-clock").is_some(), theme == "carbon");
        }
    }
}

#[gpui::test]
fn home_links_use_the_current_profile_and_respect_its_visibility_settings(cx: &mut TestAppContext) {
    use crate::mock::HostCall;
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        let profile = browser.profile();
        let home = browser.new_tab(cx, "");
        browser.activate_tab(cx, &home);
        browser.act(
            cx,
            Action::AddBookmarkAt {
                profile: profile.clone(),
                parent: None,
                index: Some(0),
                title: "Example".into(),
                url: "https://favorite.example/".into(),
            },
        );
        browser.act(
            cx,
            Action::RecordVisit {
                profile,
                title: "News".into(),
                url: "https://news.example/".into(),
                favicon: None,
            },
        );
        let (setting, expected) = if theme == "carbon" {
            ("commandBarHistory", "https://news.example/")
        } else {
            ("showBookmarks", "https://favorite.example/")
        };
        browser.patch(cx, SettingsPatch::new().set(setting, false));
        browser.redraw(cx);
        assert!(
            browser.bounds(cx, "ntp-link-0").is_none(),
            "{theme} hides links"
        );
        browser.patch(cx, SettingsPatch::new().set(setting, true));
        settle(&browser, cx);
        browser.click(cx, "ntp-link-0");
        assert!(
            browser.host.calls().iter().any(|call| matches!(
                call, HostCall::Navigate { tab, input, .. } if *tab == home && input == expected
            )),
            "{theme} opens the selected link in this tab"
        );
    }
}

fn engine_reports_the_active_page(browser: &Browser, cx: &mut TestAppContext, url: &str) {
    let Some(tab) = browser.state().active_tab(browser.window.as_str()).cloned() else {
        return;
    };
    browser.update_page(
        cx,
        &tab.id,
        yukon_state::PageUpdate {
            url: Some(if url.is_empty() {
                tab.url.clone()
            } else {
                url.to_owned()
            }),
            loading: Some(false),
            ..yukon_state::PageUpdate::default()
        },
    );
    settle(browser, cx);
}

#[gpui::test]
fn command_t_in_minimalism_after_an_engine_backed_new_tab_opens_the_command_bar(
    cx: &mut TestAppContext,
) {
    for (top, url) in [
        (false, ""),
        (false, yukon_state::tabs::BLANK_ADDRESS),
        (false, yukon_state::tabs::NEW_TAB_ADDRESS),
        (true, yukon_state::tabs::NEW_TAB_ADDRESS),
    ] {
        let label = format!("horizontal {top}, engine page {url:?}");
        let browser = open(cx, SettingsPatch::new().set("minimalismMode", true));
        if top {
            browser.set_tab_layout(cx, yukon_state::model::TabLayout::Top);
        }
        browser.new_tab(cx, "https://news.example/story");
        settle(&browser, cx);
        for keys in ["minimalism", "cmd-t", "escape", "minimalism", "cmd-t"] {
            if keys == "minimalism" {
                browser.run(cx, "toggleMinimalism");
            } else {
                browser.keys(cx, keys);
            }
            settle(&browser, cx);
            if keys == "cmd-t" {
                engine_reports_the_active_page(&browser, cx, url);
            }
        }
        assert!(
            browser.state().settings.minimalism_mode,
            "{label}: minimalism is back on"
        );
        assert!(
            browser.view(cx, |view| view.panel.is_open()),
            "{label}: the command bar is open"
        );
        assert!(
            browser.bounds(cx, "command-panel").is_some(),
            "{label}: the command bar is drawn"
        );
        assert!(
            browser.bounds(cx, "command-add").is_some(),
            "{label}: its chips are drawn"
        );
    }
}

#[gpui::test]
fn command_l_on_an_empty_card_opens_the_new_tab_bar_with_the_open_tabs(cx: &mut TestAppContext) {
    for top in [false, true] {
        let label = format!("horizontal {top}");
        let browser = open(cx, SettingsPatch::new().set("minimalismMode", true));
        if top {
            browser.set_tab_layout(cx, yukon_state::model::TabLayout::Top);
        }
        for _ in 0..3 {
            browser.new_tab(cx, "https://news.example/story");
        }
        let outcome = browser
            .host
            .store()
            .dispatch(Action::NewTab {
                window: browser.window.clone(),
                tab: yukon_state::NewTab::default(),
            })
            .expect("a blank tab");
        cx.run_until_parked();
        browser.activate_tab(cx, &outcome.tab.expect("a tab id"));
        settle(&browser, cx);
        browser.keys(cx, "escape");
        settle(&browser, cx);
        browser.keys(cx, "cmd-l");
        settle(&browser, cx);
        let (open, new_tab, rows) = browser.view(cx, |view| {
            (
                view.panel.is_open(),
                view.panel.new_tab.is_some(),
                view.panel.result.items.len(),
            )
        });
        assert!(open, "{label}: the bar opens");
        assert!(new_tab, "{label}: it is the new tab bar, as in the old app");
        assert!(rows > 0, "{label}: it lists the open tabs");
        browser.keys(cx, "cmd-l");
        settle(&browser, cx);
        assert!(
            !browser.view(cx, |view| view.panel.is_open()),
            "{label}: the command key closes it again"
        );
    }
}

#[gpui::test]
fn command_t_keeps_a_new_tab_bar_that_showed_by_itself_then_closes_it(cx: &mut TestAppContext) {
    let browser = open(cx, SettingsPatch::new().set("minimalismMode", true));
    browser.new_tab(cx, "https://news.example/story");
    settle(&browser, cx);
    let outcome = browser
        .host
        .store()
        .dispatch(Action::NewTab {
            window: browser.window.clone(),
            tab: yukon_state::NewTab::default(),
        })
        .expect("a blank tab");
    cx.run_until_parked();
    let blank = outcome.tab.expect("a tab id");
    settle(&browser, cx);
    assert_eq!(browser.active(), blank, "the blank tab is the active tab");
    let shown = |browser: &Browser, cx: &mut TestAppContext| {
        browser.view(cx, |view| {
            view.panel.is_open() && view.panel.new_tab.is_some()
        })
    };
    assert!(
        shown(&browser, cx),
        "the empty card shows the new tab bar by itself"
    );
    browser.keys(cx, "cmd-t");
    settle(&browser, cx);
    assert!(
        shown(&browser, cx),
        "the first command key keeps a bar nobody asked for, as the old app does"
    );
    browser.keys(cx, "cmd-t");
    settle(&browser, cx);
    assert!(
        !browser.view(cx, |view| view.panel.is_open()),
        "the next one closes it"
    );
}
