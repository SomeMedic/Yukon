use super::{ThemePicker, a, rows, scheme_row, section_title, set};
use crate::i18n::t;
use crate::icon_picker::symbols::SymbolWeight;
use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    PushButton, Toggle, ToggleLook, focus_ring, keyboard_focus, keyboard_only, tooltip,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::list::ListRow;
use crate::primitives::pop_up_menu::{self, PopUpChoice};
use crate::primitives::tracked_text::tracked_text;
use crate::scale::px;
use crate::settings::{SettingsDestination, rows::Pane};
use crate::window::chrome::Chrome;
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*,
};
use std::sync::Arc;
use yukon_state::tabs::Tab;
use yukon_theme::BrowserTheme;

fn heading(p: &Palette, label: &'static str, size: f32, height: f32) -> gpui::Stateful<gpui::Div> {
    let theme = p.browser_theme;
    let weight = if theme == BrowserTheme::Carbon {
        FontWeight::MEDIUM
    } else {
        FontWeight::BOLD
    };
    div()
        .id(label)
        .a11y(Role::Heading, label)
        .when(theme == BrowserTheme::Canoe, |this| {
            this.font_family("Georgia")
        })
        .overflow_hidden()
        .child(
            tracked_text(t(label), size, height, a::tracking(theme, size))
                .weight(weight)
                .color(p.text),
        )
}

fn navigation(
    p: Palette,
    emit: &Emit,
    profile: yukon_state::ProfileId,
    board: a::Board,
) -> gpui::Div {
    let tabs = [
        (
            "General",
            Icon::Sliders,
            SettingsDestination::pane(Pane::General),
        ),
        (
            "Appearance",
            Icon::Palette,
            SettingsDestination::pane(Pane::Appearance),
        ),
        ("Tabs", Icon::Tabs, SettingsDestination::pane(Pane::Tabs)),
        (
            "Search",
            Icon::Search,
            SettingsDestination::from_section("search", None)
                .unwrap_or_else(|| SettingsDestination::pane(Pane::General)),
        ),
        (
            "Privacy",
            Icon::Lock,
            SettingsDestination {
                reveal: Some("general.shareDiagnostics"),
                ..SettingsDestination::pane(Pane::General)
            },
        ),
        (
            "Extensions",
            Icon::PuzzleExtension,
            SettingsDestination::extensions(profile),
        ),
        ("About Yukon", Icon::Info, SettingsDestination::about()),
    ];
    let full = board.nav == a::NAV_WIDTH;
    let horizontal = board.nav == 0.;
    div()
        .flex_none()
        .flex()
        .flex_col()
        .w(px(if horizontal { board.width } else { board.nav }))
        .when(full, |nav| {
            nav.child(
                heading(&p, "Settings", a::NAV_HEADING, a::NAV_TITLE_HEIGHT)
                    .pl(px(a::NAV_INSET))
                    .mb(px(a::NAV_HEADER_GAP)),
            )
        })
        .child(
            div()
                .flex()
                .when(!horizontal, |this| this.flex_col())
                .gap(px(a::NAV_GAP))
                .children(
                    tabs.into_iter()
                        .enumerate()
                        .map(|(index, (label, glyph, target))| {
                            let selected = target.pane == Pane::Appearance;
                            let ink = if selected { p.form_accent } else { p.text };
                            ListRow::new(("appearance-section", index), &p)
                                .label(t(label))
                                .debug_selector(move || format!("appearance-section:{index}"))
                                .height(a::NAV_ROW)
                                .corner(a::tile(p.browser_theme))
                                .padding(if horizontal { 0. } else { a::NAV_INSET }, 0.)
                                .when(horizontal, |row| row.flex_1().min_w_0().justify_center())
                                .gap(px(a::NAV_INSET))
                                .selected(selected)
                                .on_click(emit.click(Msg::SettingsTo(target)))
                                .child(div().w(px(20.)).flex_none().flex().justify_center().child(
                                    icon(glyph, a::NAV_ICON, ink).weight(SymbolWeight::Medium),
                                ))
                                .when(full, |row| {
                                    row.child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(a::NAV_LABEL))
                                            .text_color(ink)
                                            .font_weight(if selected {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .child(t(label)),
                                    )
                                })
                                .when(!full, |row| row.tooltip(tooltip(t(label).into(), &p)))
                        }),
                ),
        )
}

#[derive(IntoElement)]
struct Position {
    p: Palette,
    emit: Emit,
    host: Arc<dyn crate::host::UiHost>,
    selected: BrowserTheme,
}

impl RenderOnce for Position {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let id = ElementId::from("appearance-tab-position");
        let focus = keyboard_focus(&id, true, window, cx);
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        let choices: Vec<_> = rows::TAB_POSITIONS
            .iter()
            .zip(BrowserTheme::ALL)
            .map(|(&(key, label), theme)| {
                PopUpChoice::new(
                    label,
                    theme == self.selected,
                    vec![set("browserTheme", key)],
                )
                .value(key)
            })
            .collect();
        let title = choices
            .iter()
            .find(|choice| choice.checked)
            .map(|choice| choice.title.clone())
            .unwrap_or_default();
        let fallback = Msg::SettingsTo(SettingsDestination {
            reveal: Some("appearance.tabPosition"),
            ..SettingsDestination::pane(Pane::Appearance)
        });
        let button = PushButton::target(
            id,
            SharedString::from(format!("{} {}", t("Position"), title)),
        );
        keyboard_only(button, &focus)
            .debug_selector(|| "appearance-tab-position".into())
            .relative()
            .flex()
            .items_center()
            .gap(px(a::ROW_GAP))
            .min_w_0()
            .cursor_pointer()
            .text_size(px(a::NAV_LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.form_accent)
            .on_click(pop_up_menu::opener(
                &self.host, &self.emit, choices, fallback,
            ))
            .child(div().min_w_0().truncate().child(title))
            .child(icon(Icon::ChevronUpDown, a::ROW_GAP, p.form_accent))
            .when(focused, |this| {
                this.child(focus_ring(p.form_accent, a::tile(p.browser_theme), false))
            })
    }
}

fn setting(p: &Palette, glyph: Icon, label: &'static str, action: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .px(px(a::ROW_PAD))
        .min_h(px(a::ROW_HEIGHT))
        .gap(px(a::ROW_GAP))
        .child(
            div()
                .flex_none()
                .w(px(a::LABEL_HEIGHT))
                .flex()
                .justify_center()
                .child(icon(glyph, a::SECTION_TITLE, p.text)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(a::LABEL))
                .line_height(px(a::LABEL_HEIGHT))
                .child(t(label)),
        )
        .child(action)
}

fn toggle(
    c: &Chrome,
    key: &'static str,
    label: &'static str,
    on: bool,
    disabled: bool,
) -> impl IntoElement {
    let emit = c.emit.clone();
    div()
        .debug_selector(move || format!("appearance-switch:{key}"))
        .id(SharedString::from(format!("appearance-switch:{key}")))
        .when(disabled, |row| {
            row.tooltip(tooltip(
                t("Turn off Minimalism mode to use this").into(),
                c.p,
            ))
        })
        .child(
            Toggle::new(key, on, c.p)
                .label(t(label))
                .look(ToggleLook::Appearance)
                .disabled(disabled)
                .on_toggle(move |next, window, cx| emit.send(set(key, next), window, cx)),
        )
}

fn tab_bar(c: &Chrome) -> gpui::Div {
    let p = c.p;
    let settings = &c.state.settings;
    let rule = || {
        div()
            .ml(px(a::ROW_RULE))
            .h(px(a::RULE_HEIGHT))
            .bg(p.divider)
    };
    let position = Position {
        p: *p,
        emit: c.emit.clone(),
        host: Arc::clone(c.host),
        selected: settings.browser_theme,
    };
    let glyph = if p.browser_theme == BrowserTheme::Canoe {
        Icon::InsetBottom
    } else {
        Icon::SidebarLeft
    };
    let audio = "Show audio icon";
    let collapse = "Shrink toolbar while scrolling";
    div()
        .debug_selector(|| "appearance-tab-bar".into())
        .relative()
        .rounded(px(a::panel(p.browser_theme)))
        .continuous_corners()
        .bg(p.panel)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(a::panel(p.browser_theme)))
                .continuous_corners()
                .border_1()
                .border_color(p.divider),
        )
        .child(setting(p, glyph, "Position", position))
        .child(rule())
        .child(setting(
            p,
            Icon::Speaker,
            audio,
            toggle(
                c,
                "showTabAudioIcon",
                audio,
                settings.show_tab_audio_icon,
                false,
            ),
        ))
        .child(rule())
        .child(setting(
            p,
            Icon::CompressVertical,
            collapse,
            toggle(
                c,
                "hideToolbarWhileScrolling",
                collapse,
                settings.hide_toolbar_while_scrolling,
                settings.minimalism_mode,
            ),
        ))
}

pub(crate) fn page(c: &Chrome, tab: &Tab) -> AnyElement {
    let p = c.p;
    let (size, height) = a::title(p.browser_theme);
    let controls = div()
        .flex_1()
        .min_w_0()
        .debug_selector(|| "appearance-controls".into())
        .child(heading(p, "Appearance", size, height).mb(px(a::TITLE_GAP)))
        .child(section_title("Browser theme").mb(px(a::PREVIEW_TITLE_GAP)))
        .child(ThemePicker {
            p: *p,
            selected: c.state.settings.browser_theme,
            emit: c.emit.clone(),
        })
        .child(scheme_row(p, &c.state.settings, c.emit, rows::MODES).my(px(a::SEGMENT_MARGIN)))
        .child(section_title("Tab bar").mb(px(a::PANEL_GAP)))
        .child(tab_bar(c))
        .child(crate::wallpaper::Picker(*p));
    let id = SharedString::from(format!("appearance-page:{}", tab.id.as_str()));
    let p = *p;
    let emit = c.emit.clone();
    let profile = c.window.profile_id.clone();
    gpui::container_query(move |size, _, _| {
        let board = a::Board::for_width(crate::scale::points(size.width));
        let controls = controls.when(board.nav == 0., |this| this.flex_none().w_full());
        div()
            .id(id)
            .debug_selector(|| "appearance-page".into())
            .size_full()
            .overflow_y_scroll()
            .bg(p.browser_surface())
            .text_color(p.text)
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .flex_none()
                    .max_w_full()
                    .w(px(board.width))
                    .flex()
                    .items_start()
                    .gap(px(board.gap))
                    .py(px(board.top))
                    .when(board.nav == 0., |this| {
                        this.flex_col().gap(px(a::PREVIEW_GAP))
                    })
                    .child(navigation(p, &emit, profile, board))
                    .child(controls),
            )
    })
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use crate::tests::support::{Browser, settle};
    use gpui::{TestAppContext, px, size};
    use yukon_state::settings::Appearance;
    use yukon_theme::BrowserTheme;

    fn open(cx: &mut TestAppContext) -> Browser {
        let browser = Browser::open_themed(cx);
        cx.simulate_window_resize(browser.handle.into(), size(px(1360.), px(852.)));
        let id = browser.new_tab(cx, "yukon://appearance");
        browser.activate_tab(cx, &id);
        settle(&browser, cx);
        browser
    }

    #[gpui::test]
    fn appearance_tab_uses_the_artboard_and_keeps_the_selected_page_and_scheme(
        cx: &mut TestAppContext,
    ) {
        let browser = open(cx);
        let id = browser.active();
        let width = |browser: &Browser, cx: &mut TestAppContext, expected: f32| {
            let page = browser.drawn(cx, "appearance-page");
            let controls = browser.drawn(cx, "appearance-controls");
            assert!(
                (f32::from(controls.size.width) - expected).abs() <= 1.,
                "{page:?} {controls:?}"
            );
            assert!(
                (f32::from(controls.top() - page.top()) - 49.).abs() <= 1.,
                "{page:?} {controls:?}"
            );
            let tab_bar = browser.drawn(cx, "appearance-tab-bar");
            assert!(tab_bar.bottom() <= page.bottom());
            assert!((f32::from(tab_bar.size.height) - 167.).abs() <= 2.);
        };
        width(&browser, cx, 735.);
        browser.click(cx, "card:appearance.theme:2");
        for (choice, expected, column) in [
            (
                "card:appearance.browserTheme:carbon",
                BrowserTheme::Carbon,
                816.,
            ),
            (
                "card:appearance.browserTheme:canoe",
                BrowserTheme::Canoe,
                816.,
            ),
            (
                "card:appearance.browserTheme:lagoon",
                BrowserTheme::Lagoon,
                735.,
            ),
        ] {
            browser.click(cx, choice);
            settle(&browser, cx);
            assert_eq!(browser.active(), id);
            assert_eq!(browser.state().settings.browser_theme, expected);
            assert_eq!(browser.state().settings.appearance, Appearance::Dark);
            width(&browser, cx, column);
        }
        browser.click(cx, "card:appearance.theme:1");
        assert_eq!(browser.state().settings.appearance, Appearance::Light);
        browser.click(cx, "card:appearance.theme:0");
        assert_eq!(browser.state().settings.appearance, Appearance::Auto);
    }

    #[gpui::test]
    fn appearance_tab_opens_from_customize_and_reuses_the_existing_tab(cx: &mut TestAppContext) {
        let browser = Browser::open_themed(cx);
        cx.simulate_window_resize(browser.handle.into(), size(px(1360.), px(852.)));
        let mut appearance = None;
        for _ in 0..2 {
            browser.keys(cx, "cmd-t");
            settle(&browser, cx);
            let count = browser.tab_count();
            let blank = browser.active();
            browser.click(cx, "ntp-customize");
            browser.click(cx, "personalize-browser-theme");
            settle(&browser, cx);
            browser.drawn(cx, "appearance-page");
            assert_eq!(browser.tab_count(), count);
            assert_eq!(browser.active(), *appearance.get_or_insert(blank));
        }
    }

    #[gpui::test]
    fn appearance_tab_keeps_all_sections_visible_at_minimum_window_width(cx: &mut TestAppContext) {
        let browser = open(cx);
        cx.simulate_window_resize(browser.handle.into(), size(px(500.), px(740.)));
        settle(&browser, cx);
        let page = browser.drawn(cx, "appearance-page");
        let first = browser.drawn(cx, "appearance-section:0");
        let last = browser.drawn(cx, "appearance-section:6");
        let controls = browser.drawn(cx, "appearance-controls");
        assert!(first.left() >= page.left());
        assert!(first.right() < last.left());
        assert!(last.right() <= page.right());
        assert!(last.bottom() < controls.top());
        assert!(controls.right() <= page.right());
    }

    #[gpui::test]
    fn appearance_tab_position_is_a_live_theme_choice(cx: &mut TestAppContext) {
        let browser = open(cx);
        let id = browser.active();
        let menu = browser.pick_from_menu(cx, "appearance-tab-position", Some("canoe"));
        assert_eq!(menu.len(), 3);
        assert!(menu[0].checked);
        assert_eq!(browser.active(), id);
        assert_eq!(browser.state().settings.browser_theme, BrowserTheme::Canoe);
        let menu = browser.pick_from_menu(cx, "appearance-tab-position", None);
        assert!(menu[2].checked);
        assert_eq!(browser.state().settings.browser_theme, BrowserTheme::Canoe);
    }

    #[gpui::test]
    fn appearance_tab_applies_each_switch_to_its_own_setting_only(cx: &mut TestAppContext) {
        let browser = open(cx);
        let initial = browser.state().settings.clone();
        browser.click(cx, "appearance-switch:showTabAudioIcon");
        assert_eq!(
            browser.state().settings.show_tab_audio_icon,
            !initial.show_tab_audio_icon
        );
        assert_eq!(
            browser.state().settings.hide_toolbar_while_scrolling,
            initial.hide_toolbar_while_scrolling
        );
        browser.click(cx, "appearance-switch:hideToolbarWhileScrolling");
        assert_eq!(
            browser.state().settings.hide_toolbar_while_scrolling,
            !initial.hide_toolbar_while_scrolling
        );
        assert_eq!(
            browser.state().settings.browser_theme,
            initial.browser_theme
        );
        assert_eq!(browser.state().settings.appearance, initial.appearance);
    }
}
