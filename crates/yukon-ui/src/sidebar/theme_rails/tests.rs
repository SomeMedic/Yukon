use crate::tests::support::{Browser, bar_open, tab_selector};
use gpui::TestAppContext;
use yukon_state::settings::SettingsPatch;

#[gpui::test]
fn themes_switch_tabs_and_open_overview_with_the_sidebar_hidden(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    let first = browser.active();
    let second = browser.new_tab(cx, "https://second.example/");
    if browser.state().sidebar_shown(browser.window.as_str()) {
        browser.toggle_sidebar(cx);
    }
    for theme in ["carbon", "canoe"] {
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        assert!(!browser.state().sidebar_shown(browser.window.as_str()));
        browser.click(cx, tab_selector("rail-tab", &first));
        assert_eq!(browser.active(), first);
        browser.click(cx, tab_selector("rail-tab", &second));
        assert_eq!(browser.active(), second);
        browser.click(cx, "rail-overview");
        browser.drawn(cx, "search-tabs");
        browser.keys(cx, "escape");
        assert_eq!(browser.active(), second);
    }
    browser.click(cx, "url-field");
    assert!(bar_open(&browser, cx));
}

#[gpui::test]
fn overflow_reveals_the_current_tab_in_both_directions(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    let first = browser.active();
    for index in 0..25 {
        browser.dispatch_new_tab(&format!("https://site{index}.example/"));
    }
    cx.run_until_parked();
    let last = browser.active();
    for theme in ["carbon", "canoe"] {
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        for active in [&first, &last] {
            browser.activate_tab(cx, active);
            browser.redraw(cx);
            let rail = browser.drawn(cx, "rail-tabs");
            let tab = browser.drawn(cx, tab_selector("rail-tab", active));
            assert!(rail.contains(&tab.center()));
        }
    }
}
