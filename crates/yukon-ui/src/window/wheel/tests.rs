use super::keys::{Input, input, shortcut};
use super::render::{COUNT, Geometry, commands};
use super::{OpenWheel, Origin};
use crate::fieldkit::{Atmosphere, Curtain, LockScope, Panel, Row};
use crate::tests::support::{Browser, hover};
use gpui::{AppContext as _, KeyDownEvent, Keystroke, TestAppContext, point, px};
use yukon_state::commands::Command;
use yukon_state::platform_copy::{Platform, command_wheel_shortcut};
use yukon_state::settings::SettingsPatch;
use yukon_state::tabs::Tab;
use yukon_state::{ProfileId, TabId, WindowId};

#[test]
fn sectors_and_dead_zone_follow_pointer_at_every_edge() {
    for size in [(1250., 830.), (251., 300.), (300., 200.), (0., 0.)] {
        let (w, h) = size;
        for anchor in [(0., 0.), (0., h), (w, h), (w, 0.), (w / 2., h / 2.)] {
            let g = Geometry::fit(Some(anchor), size);
            let (x, y) = g.center;
            assert!(x >= g.radius && x + g.radius <= w);
            assert!(y >= g.radius && y + g.radius <= h);
            assert_eq!(g.sector(g.center), None);
            assert_eq!(g.sector((x + g.radius + 1., y)), None);
            if g.radius > 0. {
                for index in 0..COUNT {
                    assert_eq!(g.sector(g.point(index)), Some(index));
                }
                assert!(g.point(0).1 < y && g.point(2).0 > x);
            }
        }
    }
    let viewport = (1200., 800.);
    assert_eq!(Geometry::fit(None, viewport).center, (600., 400.));
    assert_eq!(
        Geometry::fit(Some((480., 525.)), viewport).center,
        (480., 525.)
    );
}

fn key(name: &'static str) -> Keystroke {
    Keystroke::parse(name).unwrap()
}

#[test]
fn only_the_exact_platform_shortcut_is_taken() {
    assert_eq!(command_wheel_shortcut().format(Platform::Mac), "⌥⌘Y");
    assert!(shortcut(&key("cmd-alt-y"), Platform::Mac));
    for platform in [Platform::Linux, Platform::Windows] {
        assert!(shortcut(&key("ctrl-alt-y"), platform));
        assert!(!shortcut(&key("cmd-alt-y"), platform));
    }
    for name in [
        "ctrl-alt-y",
        "cmd-y",
        "y",
        "cmd-alt-shift-y",
        "cmd-ctrl-alt-y",
        "cmd-alt-z",
    ] {
        assert!(!shortcut(&key(name), Platform::Mac));
    }
}

#[test]
fn arrows_and_tab_wrap_and_number_keys_match_visible_badges() {
    assert_eq!(input(&key("up"), None), Some(Input::Select(7)));
    assert_eq!(input(&key("shift-tab"), Some(0)), Some(Input::Select(7)));
    assert_eq!(input(&key("right"), Some(7)), Some(Input::Select(0)));
    assert_eq!(input(&key("tab"), None), Some(Input::Select(0)));
    assert_eq!(input(&key("enter"), Some(2)), Some(Input::Finish(Some(2))));
    assert_eq!(input(&key("escape"), Some(3)), Some(Input::Finish(None)));
    for (index, digit) in ["1", "2", "3", "4", "5", "6", "7", "8"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(input(&key(digit), None), Some(Input::Finish(Some(index))));
    }
    for chord in ["9", "0", "cmd-1", "ctrl-tab", "alt-left"] {
        assert_eq!(input(&key(chord), Some(3)), None);
    }
}

#[test]
fn home_and_web_actions_use_safe_targets_and_navigation_identity() {
    let mut tab = Tab::new(
        TabId::new("tab"),
        WindowId::new("window"),
        ProfileId::new("profile"),
        "",
        0,
    );
    assert!(!Origin::new(&tab).web);
    let home = commands(false).map(|item| item.command);
    assert!(home.contains(&Command::ManageBookmarks));
    for command in [
        Command::FindInPage,
        Command::CopyUrl,
        Command::Reload,
        Command::BookmarkPage,
    ] {
        assert!(!home.contains(&command));
        assert!(commands(true).iter().any(|item| item.command == command));
    }
    tab.url = "https://example.test/".into();
    let web = Origin::new(&tab);
    assert!(web.web);
    tab.page.nav_seq += 1;
    assert!(web != Origin::new(&tab));
    tab.page.nav_seq -= 1;
    tab.profile_generation += 1;
    assert!(web != Origin::new(&tab));
}

fn enable(browser: &Browser) {
    browser.host.set_atmosphere(Atmosphere {
        wheel: true,
        ..Default::default()
    });
}

fn native_shortcut(browser: &Browser, cx: &mut TestAppContext) -> bool {
    offer_shortcut(browser, cx, false)
}

fn offer_shortcut(
    browser: &Browser,
    cx: &mut TestAppContext,
    prefer_character_input: bool,
) -> bool {
    cx.update_window(browser.handle.into(), |_, window, cx| {
        let chord = if crate::platform::current(cx).is_mac() {
            "cmd-alt-y"
        } else {
            "ctrl-alt-y"
        };
        window.offer_key_before_native_view(
            &KeyDownEvent {
                keystroke: key(chord),
                is_held: false,
                prefer_character_input,
            },
            cx,
        )
    })
    .unwrap()
}

#[gpui::test]
fn compass_opens_wheel_without_enabling_shortcut_and_click_runs_once(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    let initial = browser.active();
    let before = browser.state().tabs.len();
    assert!(!native_shortcut(&browser, cx));
    browser.click(cx, "ntp-tools");
    browser.click(cx, "tools-category:5");
    browser.host.reply_to_tool(Panel {
        rows: vec![Row::new("Wheel", "").button("Open", "wheel:open")],
        ..Default::default()
    });
    browser.click(cx, "tools-item-3");
    browser.redraw(cx);
    browser.click(cx, "tool-row-0-0");
    browser.redraw(cx);
    browser.drawn(cx, "command-wheel");
    assert!(browser.bounds(cx, "tools-panel").is_none());
    let target = browser.drawn(cx, "command-wheel-item-0").center();
    hover(&mut browser.visual(cx), target);
    let selected = browser.view(cx, |view| {
        view.wheel.active.as_ref().and_then(|wheel| wheel.selection)
    });
    assert_eq!(selected, Some(0));
    browser.click(cx, "command-wheel-item-0");
    browser.redraw(cx);
    assert_ne!(browser.active(), initial);
    assert_eq!(browser.state().tabs.len(), before + 1);
    assert!(browser.bounds(cx, "command-wheel").is_none());
}

#[gpui::test]
fn native_shortcut_and_keyboard_work_in_each_theme(cx: &mut TestAppContext) {
    for theme in ["lagoon", "carbon", "canoe"] {
        let browser = Browser::open_themed(cx);
        browser.patch(
            cx,
            SettingsPatch::new()
                .set("browserTheme", theme)
                .set("interfaceScale", 1.25),
        );
        enable(&browser);
        let at = point(px(435.), px(313.));
        hover(&mut browser.visual(cx), at);
        assert!(native_shortcut(&browser, cx));
        browser.redraw(cx);
        let panel = browser.drawn(cx, "command-wheel");
        assert!((panel.center().x - at.x).abs() <= px(1.));
        assert!((panel.center().y - at.y).abs() <= px(1.));
        let initial = browser.active();
        browser.keys(cx, "escape");
        browser.redraw(cx);
        assert!(browser.bounds(cx, "command-wheel").is_none());
        assert_eq!(browser.active(), initial);
        browser.keys(cx, "cmd-alt-y");
        browser.redraw(cx);
        browser.drawn(cx, "command-wheel");
        browser.keys(cx, "right enter");
        browser.redraw(cx);
        assert_ne!(browser.active(), initial);
        assert!(browser.bounds(cx, "command-wheel").is_none());
    }
}

#[gpui::test]
fn outside_press_and_tab_switch_cancel_the_wheel(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    enable(&browser);
    assert!(native_shortcut(&browser, cx));
    browser.redraw(cx);
    browser.drawn(cx, "command-wheel");
    browser.click_at(cx, point(px(10.), px(10.)));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "command-wheel").is_none());
    assert!(native_shortcut(&browser, cx));
    browser.redraw(cx);
    browser.drawn(cx, "command-wheel");
    browser.dispatch_new_tab("https://example.test/other");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "command-wheel").is_none());
}

#[gpui::test]
fn an_existing_binding_keeps_precedence_over_the_optional_shortcut(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    enable(&browser);
    assert!(!offer_shortcut(&browser, cx, true));
    cx.update(|cx| {
        let chord = if crate::platform::current(cx).is_mac() {
            "cmd-alt-y"
        } else {
            "ctrl-alt-y"
        };
        cx.bind_keys([gpui::KeyBinding::new(
            chord,
            crate::keybindings::Dismiss,
            None,
        )]);
    });
    assert!(!native_shortcut(&browser, cx));
    browser.keys(cx, "cmd-alt-y");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "command-wheel").is_none());
}

#[gpui::test]
fn privacy_modes_block_both_entry_points_before_the_next_render(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    enable(&browser);
    for scope in [Some(LockScope::Tab), Some(LockScope::Workspace), None] {
        browser.host.set_private_lock(scope);
        if scope.is_none() {
            browser.host.set_curtain(Curtain::Hidden);
        }
        assert!(!native_shortcut(&browser, cx));
        browser.update(cx, |view, window, cx| {
            view.on_open_wheel(&OpenWheel, window, cx);
            assert!(view.wheel.active.is_none());
        });
    }
}

#[gpui::test]
fn new_tab_number_keys_dispatch_while_the_home_search_is_idle(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    enable(&browser);
    browser.new_tab(cx, "");
    browser.redraw(cx);
    browser.keys(cx, "cmd-alt-y");
    browser.redraw(cx);
    browser.drawn(cx, "command-wheel");
    browser.keys(cx, "5");
    browser.redraw(cx);
    assert_eq!(
        crate::tests::support::popover(&browser),
        Some(yukon_state::windows::Popover::Downloads),
    );
    assert!(browser.bounds(cx, "command-wheel").is_none());
}

#[gpui::test]
fn entering_privacy_during_selection_cannot_run_a_stale_action(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    enable(&browser);
    let initial = browser.active();
    assert!(native_shortcut(&browser, cx));
    browser.redraw(cx);
    browser.drawn(cx, "command-wheel");
    browser.host.set_private_lock(Some(LockScope::Workspace));
    browser.update(cx, |view, window, cx| {
        view.wheel_finish(Some(0), window, cx);
        assert!(view.wheel.active.is_none());
    });
    assert_eq!(browser.active(), initial);
}
