use gpui::TestAppContext;
use yukon_state::settings::SettingsPatch;
use yukon_state::windows::Popover;

use crate::tests::support::{Browser, popover};

#[gpui::test]
fn themed_headers_target_the_current_tab_and_keep_overflow_reachable(cx: &mut TestAppContext) {
    use crate::host_data::ExtensionItem;
    use crate::mock::HostCall;

    let extension = |id: &str, index| ExtensionItem {
        id: id.into(),
        name: id.into(),
        enabled: true,
        pinned: true,
        pinned_index: Some(index),
        has_action: true,
        action_enabled: true,
        ..Default::default()
    };
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        browser
            .host
            .set_extensions(vec![extension("b", 1), extension("a", 0)]);
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        browser.redraw(cx);
        let first = browser.drawn(cx, "toolbar-action:a");
        let second = browser.drawn(cx, "toolbar-action:b");
        let share = browser.drawn(cx, "url-share");
        let tools = browser.drawn(cx, "ntp-tools");
        assert!(first.right() <= second.left() && second.right() <= tools.left());
        assert!(tools.right() <= share.left());
        browser.click(cx, "toolbar-action:a");
        assert!(browser.host.calls().contains(&HostCall::Extension {
            tab: browser.active(),
            extension: "a".into(),
        }));
        browser
            .host
            .set_extensions((0..8).map(|i| extension(&i.to_string(), i)).collect());
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(520.), gpui::px(700.)),
        );
        browser.redraw(cx);
        let overflow = browser.drawn(cx, "toolbar-extensions");
        let tools = browser.drawn(cx, "ntp-tools");
        assert!(overflow.right() <= tools.left());
        assert!(tools.right() <= browser.drawn(cx, "toolbar-new-tab").left());
        assert!(browser.bounds(cx, "toolbar-action:7").is_none());
        browser.click(cx, "toolbar-extensions");
        browser.click(cx, "menu-extension:7");
        assert!(browser.host.calls().contains(&HostCall::Extension {
            tab: browser.active(),
            extension: "7".into(),
        }));
    }
}

#[gpui::test]
fn compact_menus_keep_page_actions_reachable(cx: &mut TestAppContext) {
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(
            cx,
            SettingsPatch::new()
                .set("browserTheme", theme)
                .set("interfaceScale", 1.5),
        );
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(520.), gpui::px(700.)),
        );
        browser.redraw(cx);
        assert!(browser.bounds(cx, "downloads-button").is_none());
        let menu = browser.drawn(cx, "app-menu-button");
        assert!(menu.right() <= gpui::px(520.));
        if theme != "canoe" {
            let field = browser.drawn(cx, "url-field");
            assert!(field.size.width > gpui::px(24.), "{theme} {field:?}");
            assert!(field.right() <= menu.left());
            if theme == "lagoon" {
                let tabs = browser.drawn(cx, "toolbar-sidebar");
                assert!(tabs.right() <= field.left());
                let tab = browser.active();
                browser.host.set_media_access(
                    &tab,
                    crate::host_data::MediaCapture {
                        camera: true,
                        microphone: false,
                        screen: false,
                    },
                );
                browser.host.set_site_page(
                    tab,
                    Some(crate::site::SitePage {
                        popups: vec![crate::site::model::BlockedPopupItem {
                            id: "blocked".into(),
                            url: "https://example.org/popup".into(),
                            origin: "https://example.org".into(),
                        }],
                        ..Default::default()
                    }),
                );
                browser.redraw(cx);
                let field = browser.drawn(cx, "url-field");
                let capture = browser.drawn(cx, "url-capture");
                let blocked = browser.drawn(cx, "url-popups");
                assert!(field.size.width > gpui::px(24.));
                assert!(field.right() <= capture.left() && capture.right() <= blocked.left());
                assert!(blocked.right() <= menu.left());
            }
        }
        let entries = browser.pick_from_menu(cx, "app-menu-button", Some("downloads"));
        for command in ["downloads", "newTab", "share", "bookmarkPage", "searchTabs"] {
            assert!(
                entries
                    .iter()
                    .any(|item| item.id == command && item.enabled),
                "{theme} {command}"
            );
        }
        assert_eq!(popover(&browser), Some(Popover::Downloads));
    }
}

#[gpui::test]
fn compass_stays_on_the_site_and_dismisses_on_escape_or_tab_change(cx: &mut TestAppContext) {
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        let active = browser.dispatch_new_tab("https://example.org/article");
        browser.redraw(cx);
        browser.click(cx, "ntp-tools");
        browser.redraw(cx);
        let compass = browser.drawn(cx, "ntp-tools");
        assert!(compass.bottom() < browser.drawn(cx, "tools-panel").top());
        browser.click(cx, "tools-category:4");
        browser.drawn(cx, "tools-item-2");
        assert_eq!(browser.active(), active);
        browser.keys(cx, "escape");
        browser.redraw(cx);
        assert!(browser.bounds(cx, "tools-panel").is_none());
        browser.click(cx, "ntp-tools");
        browser.drawn(cx, "tools-panel");
        let next = browser.dispatch_new_tab("https://example.org/other");
        browser.redraw(cx);
        assert_eq!(browser.active(), next);
        browser.drawn(cx, "ntp-tools");
        assert!(browser.bounds(cx, "tools-panel").is_none());
    }
}

#[gpui::test]
fn site_and_tab_controls_keep_their_own_hit_targets(cx: &mut TestAppContext) {
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        browser.redraw(cx);
        if theme == "canoe" {
            let tabs = browser.drawn(cx, "toolbar-sidebar");
            let bookmark = browser.drawn(cx, "url-bookmark");
            let menu = browser.drawn(cx, "app-menu-button");
            assert!(tabs.right() < bookmark.left() && bookmark.right() < menu.left());
        } else {
            let site = browser.drawn(cx, "url-site-controls");
            let address = browser.drawn(cx, "url-field");
            assert!(site.right() <= address.left());
            browser.click(cx, "url-site-controls");
            assert_eq!(popover(&browser), Some(Popover::SiteControls));
        }
    }
}

#[gpui::test]
fn overview_releases_the_address_area_when_closed(cx: &mut TestAppContext) {
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        browser.redraw(cx);
        let active = browser.active();
        browser.keys(cx, "cmd-shift-a");
        browser.redraw(cx);
        let title = browser.drawn(cx, "theme-overview-title");
        if theme != "canoe" {
            let site = browser.drawn(cx, "url-site-controls");
            let action = browser.drawn(
                cx,
                if theme == "carbon" {
                    "url-bookmark"
                } else {
                    "toolbar-reload"
                },
            );
            assert!(site.right() <= title.left() && title.right() <= action.left());
        }
        assert_eq!(
            browser.bounds(cx, "url-field").is_some(),
            theme == "canoe",
            "{theme}"
        );
        browser.keys(cx, "escape");
        browser.redraw(cx);
        assert!(browser.bounds(cx, "theme-overview-title").is_none());
        assert_eq!(browser.active(), active);
        browser.drawn(cx, "url-field");
    }
}

#[test]
fn only_native_pages_get_localized_address_labels() {
    crate::i18n::with_locale(crate::i18n::Locale::Russian, || {
        assert_eq!(
            super::super::chrome::internal_title("yukon://bookmarks?q=Test"),
            Some("Закладки")
        );
        assert_eq!(
            super::super::chrome::internal_title("yukon://appearance"),
            Some("Оформление")
        );
        for url in [
            "https://yukon.example/history",
            "yukon://history.example",
            "yukon://extensions.evil",
            "https://example.com/yukon://downloads",
        ] {
            assert!(super::super::chrome::internal_title(url).is_none());
        }
    });
}
