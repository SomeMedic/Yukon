use gpui::{
    AnyElement, App, FontWeight, IntoElement, MouseButton, ParentElement, SharedString, Styled,
    Window, div, point, prelude::*,
};
use yukon_state::commands::Command;
use yukon_state::windows::WindowKind;
use yukon_theme::layout::{navigation::lagoon::*, sidebar};
use yukon_theme::tokens::{opacity, radius, space, system};

use crate::bookmarks_bar::BarCtx;
use crate::chrome_slots::{self, SlotId};
use crate::i18n::t;
use crate::look::Palette;
use crate::msg::{MenuTarget, Msg};
use crate::primitives::controls::{IconButton, TabControl};
use crate::primitives::fade_label::fade_label;
use crate::primitives::glass;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::virtual_list::{VirtualItem, virtual_list};
use crate::scale::px;
use crate::window::chrome::Chrome;

use super::model::Entry;
use super::{app_menu, drag, group_list, header, list_motion, live_folders, scroll_edge, tab_row};

mod collections;

#[derive(Clone, Copy)]
pub(super) struct TabStyle {
    clear: bool,
}

impl TabStyle {
    pub(super) fn frame(
        self,
        row: gpui::Stateful<gpui::Div>,
        indent: f32,
    ) -> gpui::Stateful<gpui::Div> {
        row.h(px(ROW_HEIGHT))
            .pl(px(INSET + indent))
            .pr(px(ROW_CLOSE_INSET))
            .rounded(px(ROW_CORNER))
            .gap(px(space::ML))
    }

    pub(super) fn fill(
        self,
        p: &Palette,
        active: bool,
        selected: bool,
    ) -> super::row_look::RowFill {
        let wash = if self.clear {
            p.text.opacity(WATER_SELECTED)
        } else {
            p.accent.opacity(opacity::CONTAINER_TINT_ALPHA)
        };
        super::row_look::RowFill {
            rest: (active || selected).then_some(wash),
            hover: Some(p.tab_hover),
            pressed: Some(p.tab_pressed),
            border: None,
            glow: false,
        }
    }

    pub(super) fn title(self, c: &Chrome, title: SharedString, active: bool) -> AnyElement {
        let ink = if active && !self.clear {
            c.p.accent
        } else {
            c.p.text
        };
        fade_label(title, ink, c.points(ROW_TEXT))
            .weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .line_height(c.points(space::XXL))
            .into_any_element()
    }

    pub(super) fn favicon(
        self,
        c: &Chrome,
        tab: &yukon_state::tabs::Tab,
        favicon: &crate::primitives::favicon::Favicon,
    ) -> AnyElement {
        use crate::primitives::favicon::{Favicon, render_favicon};
        let image = if matches!(favicon, Favicon::NewTab) {
            let ink = if c.is_active(&tab.id) {
                c.p.text_selected
            } else {
                c.p.text
            };
            icon(Icon::PlusApp, 17., ink).into_any_element()
        } else {
            super::row_look::visible_mark(favicon, ROW_ICON, c.p, c.p.dark || self.clear)
                .unwrap_or_else(|| render_favicon(favicon, ROW_ICON, c.p))
        };
        let slot = tab_row::row_key("tab-icon", tab.id.as_str());
        div()
            .flex_none()
            .w(px(ROW_ICON_BOX))
            .flex()
            .items_center()
            .justify_center()
            .debug_selector(move || slot.to_string())
            .child(crate::media::tab_badges::with_badges(
                c, tab, ROW_ICON, image,
            ))
            .into_any_element()
    }

    pub(super) fn close(self, c: &Chrome, tab: &yukon_state::tabs::Tab) -> IconButton {
        tab_row::close_button(c, tab)
            .glyph(ROW_CLOSE_ICON)
            .color(c.p.text_selected)
            .selector("row-close")
    }
}

fn sidebar_palette(p: &Palette, clear: bool) -> Palette {
    let mut colors = *p;
    if clear {
        let white = hsla(system::BADGE_INK);
        colors.text = white;
        colors.text_tab = white;
        colors.text_selected = white;
        colors.text_secondary = white.opacity(WATER_SECONDARY);
        colors.icon = white;
        colors.downloads_tint = white;
        colors.tab_hover = white.opacity(WATER_HOVER);
        colors.tab_pressed = white.opacity(WATER_PRESSED);
        colors.tab_selected = white.opacity(WATER_SELECTED);
        colors.toolbar_hover = colors.tab_hover;
        colors.toolbar_pressed = colors.tab_pressed;
    } else {
        colors.text_tab = p.text;
        colors.text_selected = p.accent;
        colors.text_secondary = if crate::look::system_increase_contrast() {
            p.text
        } else {
            p.text.opacity(PAGE_SECONDARY)
        };
        colors.downloads_tint = p.text;
    }
    colors.glass = false;
    colors
}

fn action(c: &Chrome, id: &'static str, glyph: Icon, size: f32, command: Command) -> IconButton {
    let label = t(command.title(None));
    IconButton::new(id, glyph, c.p)
        .selector(id)
        .square(PROFILE_SIZE, radius::control())
        .glyph(size)
        .color(c.p.text)
        .tooltip(label, c.p)
        .label(label)
        .on_click(c.emit.click(Msg::command(command.id())))
}

fn profile(c: &Chrome) -> AnyElement {
    let private = c.window.kind == WindowKind::Incognito;
    let profile = c.state.profile(c.window.profile_id.as_str());
    let name = if private {
        t("Incognito")
    } else {
        profile.map_or_else(|| t("Profile"), |profile| profile.name.as_str())
    };
    let badge = if let Some(profile) = profile.filter(|_| !private) {
        crate::profiles::profile_badge(c.host.as_ref(), profile, PROFILE_SIZE)
    } else {
        icon(Icon::Incognito, ROW_ICON, c.p.text).into_any_element()
    };
    let emit = c.emit.clone();
    let context = c.emit.clone();
    let profile_id = c.window.profile_id.clone();
    let button = if private {
        TabControl::frame("lagoon-profile", PROFILE_SIZE, ROW_CORNER)
    } else {
        TabControl::action("lagoon-profile", name.to_owned(), PROFILE_SIZE, ROW_CORNER)
    }
    .debug_selector(|| "profile-indicator".into())
    .flex_1()
    .min_w_0()
    .gap(px(space::ML))
    .child(badge)
    .child(
        div()
            .min_w_0()
            .truncate()
            .text_size(px(c.points(PROFILE_TEXT)))
            .font_weight(FontWeight::SEMIBOLD)
            .child(SharedString::from(name.to_owned())),
    )
    .when(!private, |button| {
        TabControl::interactive(button, c.p)
            .child(icon(Icon::ChevronUpDown, INSET, c.p.text_secondary))
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                context.send(
                    Msg::Menu(Some((
                        MenuTarget::ProfileItem(profile_id.clone()),
                        event.position,
                    ))),
                    window,
                    cx,
                );
            })
            .on_click(move |event, window, cx| {
                emit.send(
                    Msg::Menu(Some((MenuTarget::Profile, event.position()))),
                    window,
                    cx,
                );
            })
    });
    div()
        .flex_none()
        .flex()
        .items_center()
        .pl(px(space::ML))
        .pr(px(space::XS))
        .mt(px(EDGE))
        .mb(px(PROFILE_GAP))
        .child(button)
        .child(app_menu::button(
            c.emit,
            c.p,
            Icon::Ellipsis,
            PROFILE_SIZE,
            radius::control(),
            17.,
            || {
                point(
                    px(EDGE + WIDTH - INSET - PROFILE_SIZE),
                    px(EDGE + HEADER_HEIGHT + EDGE + PROFILE_SIZE),
                )
            },
        ))
        .into_any_element()
}

fn heading(c: &Chrome, label: &'static str, button: IconButton) -> gpui::Div {
    div()
        .flex_none()
        .h(px(SECTION_HEIGHT))
        .pl(px(INSET))
        .pr(px(space::M))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(c.points(SECTION_TEXT)))
        .text_color(c.p.text_secondary)
        .font_weight(FontWeight::SEMIBOLD)
        .child(t(label))
        .child(
            button
                .square(space::XXXL, radius::control())
                .color(c.p.text_secondary),
        )
}

fn tabs(c: &Chrome, clear: bool, key: &str, handle: &gpui::ScrollHandle) -> AnyElement {
    let entries = &c.sections.unpinned;
    let window = c.window.id.as_str();
    let mut moving = super::motion_rows(c);
    let style = TabStyle { clear };
    let revision = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        c.sections.structural_generation.hash(&mut hasher);
        ROW_HEIGHT.to_bits().hash(&mut hasher);
        sidebar::row_height().to_bits().hash(&mut hasher);
        sidebar::row_gap().to_bits().hash(&mut hasher);
        hasher.finish()
    };
    virtual_list(SharedString::from(format!("sidebar-rows:{key}")), handle)
        .items_with(revision, entries.len(), |ix| {
            let entry = &entries[ix];
            let height = match entry {
                Entry::Tab { .. } => ROW_HEIGHT,
                _ => super::model::entry_height(c.state, window, entry),
            };
            VirtualItem::new(super::entry_key(entry), height)
        })
        .keep(super::active_entry_key(c))
        .keep(std::mem::take(&mut moving.keys))
        .viewport_hint(c.layout.height)
        .render_all(drag::needs_every_row(window))
        .scope(SharedString::from(window.to_owned()))
        .render(|ix, _| match &entries[ix] {
            Entry::Tab { tab, depth } => {
                chrome_slots::compose(SlotId::SidebarTabRow, window, Some(tab.id.as_str()), || {
                    tab_row::tab_row_with(c, tab, *depth, Some(style))
                })
            }
            entry => group_list::entry(c, entry, &moving),
        })
}

fn list(c: &Chrome, clear: bool, bar: &BarCtx) -> AnyElement {
    let profile = &c.window.profile_id;
    let key = format!("{}:{profile}", c.window.id);
    let handle = scroll_edge::handle(&key);
    let pins = live_folders::pinned_list(
        c,
        profile,
        &c.sections.pinned,
        (&key, &handle),
        c.layout.height,
    );
    let pinned_end = pins.as_ref().is_some_and(|(_, inside)| *inside);
    let new_tab = action(c, "lagoon-new-tab", Icon::Plus, space::XL, Command::NewTab);
    div()
        .id(SharedString::from(format!("sidebar-list:{key}")))
        .debug_selector(|| "sidebar-list".into())
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&handle)
        .child(list_motion::root_probe(
            c.window.id.as_str(),
            profile.as_str(),
        ))
        .child(collections::render(c, bar))
        .children(drag::pin_slot_gap(c))
        .when(!c.sections.tiles.is_empty(), |el| {
            el.child(super::tile_grid(
                c,
                profile,
                INNER,
                drag::GridPlace::Scrolling,
            ))
        })
        .children(pins.map(|(list, _)| list))
        .when(!pinned_end, |el| el.child(drag::pinned_tail(c)))
        .child(
            heading(c, "Tabs", new_tab)
                .mt(px(TABS_MARGIN))
                .mb(px(SECTION_GAP)),
        )
        .child(
            div()
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .child(list_motion::section_edge_probe(
                    c.window.id.as_str(),
                    profile.as_str(),
                    list_motion::SectionEdge::ListTop,
                ))
                .child(tabs(c, clear, &key, &handle)),
        )
        .children(tab_row::list_end_gap(c))
        .child(list_motion::closing_gap(c.window.id.as_str()))
        .child(super::empty_area(c, &key, false))
        .into_any_element()
}

fn footer(c: &Chrome) -> AnyElement {
    div()
        .flex_none()
        .h(px(FOOTER_HEIGHT))
        .px(px(INSET))
        .flex()
        .items_center()
        .justify_between()
        .child(action(
            c,
            "lagoon-bookmarks",
            Icon::Book,
            17.,
            Command::ManageBookmarks,
        ))
        .child(action(
            c,
            "lagoon-history",
            Icon::Clock,
            17.,
            Command::ShowHistory,
        ))
        .child(header::downloads_button(
            c,
            crate::popovers::downloads::ButtonSpot::Lagoon,
        ))
        .child(action(
            c,
            "lagoon-settings",
            Icon::Gear,
            18.,
            Command::OpenSettings,
        ))
        .into_any_element()
}

pub(crate) fn render(
    chrome: &Chrome<'_>,
    home: bool,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let glass = chrome.p.glass && crate::look::glass_permitted() && !chrome.look.high_contrast;
    let clear = home && glass;
    let mut look = chrome.look.clone();
    look.p = sidebar_palette(chrome.p, clear);
    look.glass = false;
    let c = &Chrome {
        drag_source: chrome.drag_source.clone(),
        memo: chrome.memo.clone(),
        look: &look,
        p: &look.p,
        ..*chrome
    };
    let bar = BarCtx::of(chrome, cx);
    let panel = div()
        .id("lagoon-sidebar")
        .debug_selector(|| "lagoon-sidebar".into())
        .absolute()
        .left(px(EDGE))
        .top(px(EDGE))
        .bottom(px(EDGE))
        .w(px(WIDTH))
        .rounded(px(CORNER))
        .overflow_hidden()
        .when(!glass, |el| el.bg(c.p.panel))
        .when(clear, |el| {
            let area = crate::window::layout::Rect::new(
                EDGE,
                EDGE,
                WIDTH,
                (chrome.layout.height - EDGE * 2.).max(0.),
            );
            el.child(crate::window::browser_surface::water_glass(
                chrome, area, CORNER,
            ))
        })
        .when(glass && !clear, |el| {
            let tint = if chrome.window.profile_id.is_incognito()
                || chrome.window.kind == WindowKind::Incognito
            {
                c.p.panel
            } else {
                hsla(panel_tint(
                    c.p.dark,
                    chrome.lagoon_site_tint().map(|[top, _]| top),
                ))
            };
            el.child(glass::regular_glass_fill(CORNER))
                .child(div().absolute().size_full().rounded(px(CORNER)).bg(tint))
        });
    let toggle = action(
        c,
        "lagoon-sidebar-toggle",
        Icon::SidebarLeft,
        17.,
        Command::ToggleSidebar,
    );
    panel
        .child(
            div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .py(px(space::XS))
                .px(px(INSET))
                .text_color(c.p.text)
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .pr(px(TOGGLE_INSET))
                        .h(px(HEADER_HEIGHT))
                        .child(header::window_drag(div().flex_1().h_full()))
                        .child(toggle),
                )
                .child(profile(c))
                .child(list(c, clear, &bar))
                .child(footer(c)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::support::{Browser, leak, tab_row, tab_row_selector};
    use gpui::TestAppContext;
    use yukon_state::model::TabPin;
    use yukon_state::persistence::session::{LoadOptions, SessionData};
    use yukon_state::settings::SettingsPatch;

    fn lagoon(cx: &mut TestAppContext) -> Browser {
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("browserTheme", "lagoon"));
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        browser.redraw(cx);
        let sidebar = browser.drawn(cx, "lagoon-sidebar");
        assert_eq!(sidebar.origin, point(gpui::px(15.), gpui::px(15.)));
        assert_eq!(sidebar.size, gpui::size(gpui::px(244.), gpui::px(822.)));
        browser
    }

    #[gpui::test]
    fn clicking_a_row_switches_tabs_and_its_close_button_removes_only_that_tab(
        cx: &mut TestAppContext,
    ) {
        let browser = lagoon(cx);
        let first = browser.active();
        let second = browser.new_tab(cx, "https://second.test/");
        browser.activate_tab(cx, &second);
        browser.settle_rows(cx);
        browser.click(cx, tab_row_selector(&first));
        assert_eq!(browser.active(), first);
        browser.redraw(cx);
        let row = tab_row(&browser, cx, &first);
        let close = browser.drawn(cx, "row-close");
        assert_eq!(row.size.height, gpui::px(42.));
        assert!(row.contains(&close.center()));
        browser.click(cx, "row-close");
        assert!(browser.state().tab(first.as_str()).is_none());
        assert_eq!(browser.active(), second);
        assert_eq!(browser.tab_count(), 1);
    }

    #[gpui::test]
    fn plus_opens_a_new_home_tab_in_the_current_window(cx: &mut TestAppContext) {
        let browser = lagoon(cx);
        let first = browser.active();
        browser.click(cx, "lagoon-new-tab");
        browser.redraw(cx);
        assert_eq!(browser.tab_count(), 2);
        assert_ne!(browser.active(), first);
        assert!(
            browser
                .state()
                .active_tab(browser.window.as_str())
                .unwrap()
                .shows_new_tab()
        );
        browser.drawn(cx, "new-tab-page");
        browser.drawn(cx, "lagoon-sidebar");
    }

    #[gpui::test]
    fn the_book_button_opens_the_bookmarks_manager(cx: &mut TestAppContext) {
        let browser = lagoon(cx);
        browser.click(cx, "lagoon-bookmarks");
        browser.redraw(cx);
        assert_eq!(
            browser
                .state()
                .active_tab(browser.window.as_str())
                .unwrap()
                .url,
            "yukon://bookmarks"
        );
        browser.drawn(cx, "bookmarks-page");
    }

    #[gpui::test]
    fn the_toolbar_can_bring_back_the_hidden_sidebar(cx: &mut TestAppContext) {
        let browser = lagoon(cx);
        let active = browser.active();
        browser.click(cx, "lagoon-sidebar-toggle");
        browser.redraw(cx);
        assert!(!browser.state().sidebar_shown(browser.window.as_str()));
        assert!(browser.bounds(cx, "lagoon-sidebar").is_none());
        browser.click(cx, "toolbar-sidebar");
        browser.redraw(cx);
        assert!(browser.state().sidebar_shown(browser.window.as_str()));
        browser.drawn(cx, "lagoon-sidebar-toggle");
        browser.drawn(cx, tab_row_selector(&active));
        assert_eq!(browser.active(), active);
    }

    #[gpui::test]
    fn the_wheel_reveals_more_tabs_without_moving_the_footer(cx: &mut TestAppContext) {
        let browser = lagoon(cx);
        let first = browser.active();
        let tabs: Vec<_> = (0..48)
            .map(|i| browser.dispatch_new_tab(&format!("https://{i}.example.org/")))
            .collect();
        browser.activate_tab(cx, &first);
        browser.redraw(cx);
        browser.settle_rows(cx);
        let key = format!("{}:{}", browser.window, browser.profile());
        let handle = scroll_edge::handle(&key);
        let viewport = browser.drawn(cx, "sidebar-list");
        let footer = browser.drawn(cx, "lagoon-bookmarks");
        let before = handle.offset().y;
        assert!(handle.max_offset().y > viewport.size.height);
        let mut visual = browser.visual(cx);
        visual.simulate_event(gpui::ScrollEvent {
            position: viewport.center(),
            delta: gpui::ScrollDelta::Pixels(point(gpui::px(0.), gpui::px(-900.))),
            ..Default::default()
        });
        visual.run_until_parked();
        browser.redraw(cx);
        assert!(handle.offset().y < before);
        assert_eq!(browser.drawn(cx, "lagoon-bookmarks"), footer);
        let visible = tabs
            .iter()
            .find(|tab| {
                browser
                    .bounds(cx, tab_row_selector(tab))
                    .is_some_and(|row| {
                        viewport.contains(&row.center()) && row.center().y >= viewport.center().y
                    })
            })
            .expect("a tab is clickable in the lower half of the scrolled viewport");
        browser.click(cx, tab_row_selector(visible));
        assert_eq!(&browser.active(), visible);
    }

    #[gpui::test]
    fn pinned_tiles_rows_and_group_members_can_each_be_activated(cx: &mut TestAppContext) {
        let browser = lagoon(cx);
        let tile = browser.active();
        let pinned = browser.new_tab(cx, "https://pinned.test/");
        let a = browser.new_tab(cx, "https://a.test/");
        let b = browser.new_tab(cx, "https://b.test/");
        browser.set_pin(cx, &tile, Some(TabPin::TILE));
        browser.set_pin(cx, &pinned, Some(TabPin::Row));
        browser.group_tabs(cx, vec![a.clone(), b.clone()], "Research", false);
        browser.redraw(cx);
        browser.settle_tiles(cx);
        browser.settle_rows(cx);
        browser.click(cx, leak(format!("tile:{tile}")));
        assert_eq!(browser.active(), tile);
        browser.click(cx, tab_row_selector(&pinned));
        assert_eq!(browser.active(), pinned);
        browser.click(cx, "group-header");
        assert!(browser.state().group_of(a.as_str()).unwrap().collapsed);
        browser.settle_rows(cx);
        browser.click(cx, "group-header");
        assert!(!browser.state().group_of(a.as_str()).unwrap().collapsed);
        browser.settle_rows(cx);
        for member in [a, b] {
            browser.click(cx, tab_row_selector(&member));
            assert_eq!(browser.active(), member);
        }
    }

    #[test]
    fn selection_uses_white_on_the_water_and_the_theme_accent_on_pages() {
        let state =
            yukon_state::BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0);
        for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
            let palette = crate::look::Look::new(&state, "missing", appearance).p;
            for clear in [false, true] {
                let p = sidebar_palette(&palette, clear);
                let expected = if clear {
                    hsla(system::BADGE_INK).opacity(0.23)
                } else {
                    palette.accent.opacity(0.14)
                };
                let style = TabStyle { clear };
                assert_eq!(style.fill(&p, true, false).rest, Some(expected));
                assert_eq!(style.fill(&p, false, false).rest, None);
                assert!(!p.glass);
            }
        }
    }
}
