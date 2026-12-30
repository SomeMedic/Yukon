use std::sync::Arc;

use gpui::{AnyElement, App, Div, div, point, prelude::*};
use yukon_state::commands::Command;
use yukon_theme::BrowserTheme;
use yukon_theme::layout::navigation::toolbar as metrics;
use yukon_theme::tokens::opacity;

use crate::content::find_bar::with_shortcut;
use crate::content::nav_buttons::{HistoryButton, NavPlace, ReloadButton, back_msgs, history_of};
use crate::content::toolbar::{self, ToolbarInk};
use crate::i18n::t;
use crate::keybindings::hint;
use crate::msg::Msg;
use crate::primitives::controls::IconButton;
use crate::primitives::glass;
use crate::primitives::icons::Icon;
use crate::primitives::theme_bridge::{hsla, neutral_ink};
use crate::primitives::tokens::{capsule, radius, space, type_size, typography::TextRole};
use crate::scale::px;
use crate::sidebar::{app_menu, header::window_menu};
use crate::window::chrome::{Chrome, tab_title};
use crate::window::layout::Rect;
use crate::window::page_overlays::HistoryDirection;

mod address;
pub(crate) use address::paired_hosts;
mod geometry;
mod private;
pub(super) use private::private_header;
#[cfg(all(test, target_os = "macos"))]
mod tests;

use geometry::Header;

fn at(rect: Rect) -> Div {
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.w))
        .h(px(rect.h))
}

fn plate(c: &Chrome, id: &'static str, rect: Rect, clear: bool) -> Div {
    let radius = capsule(rect.h);
    let base = at(rect).rounded(px(radius));
    if !c.p.glass {
        return base.bg(c.p.panel).border_1().border_color(c.p.hairline);
    }
    if clear {
        base.child(crate::window::browser_surface::water_glass(c, rect, radius))
    } else {
        base.child(
            div()
                .id(id)
                .absolute()
                .inset_0()
                .child(glass::regular_glass_fill(radius)),
        )
    }
}

fn ink(c: &Chrome, home: bool) -> ToolbarInk {
    let mut ink = toolbar::ink_for(c, None);
    let light = c.p.browser_theme == BrowserTheme::Lagoon && home && c.p.glass;
    ink.icon = if home
        && !c.look.high_contrast
        && c.p.browser_theme != BrowserTheme::Lagoon
        && crate::ntp::scene_dark(c) != c.p.dark
    {
        neutral_ink(!c.p.dark)
    } else if light {
        neutral_ink(true)
    } else if c.p.browser_theme == BrowserTheme::Carbon && !c.look.high_contrast {
        c.p.text.opacity(metrics::CARBON_ICON)
    } else {
        c.p.text
    };
    if light {
        ink.hover = ink.icon.opacity(opacity::TINT_WASH);
        ink.pressed = ink.icon.opacity(opacity::CONTAINER_GLOSS_ALPHA);
    }
    ink.icon_disabled = ink.icon.opacity(metrics::DISABLED_ICON);
    ink
}

fn button(
    c: &Chrome,
    ink: ToolbarInk,
    id: &'static str,
    command: Command,
    icon: Icon,
    glyph: f32,
) -> IconButton {
    let key = command.id();
    let title = command.title(None);
    let unavailable = match command {
        Command::Share => c
            .active
            .is_none_or(|tab| !crate::content::toolbar_menus::shareable(&tab.url)),
        Command::BookmarkPage => c.active.is_none_or(|tab| tab.url.is_empty()),
        _ => false,
    };
    IconButton::new(id, icon, c.p)
        .selector(id)
        .square(space::HUGE, radius::toolbar())
        .glyph(glyph)
        .color(ink.icon)
        .fills(ink.hover, ink.pressed)
        .label(t(title))
        .tooltip(with_shortcut(title, hint(c.state, key)), c.p)
        .disabled(unavailable || command.refusal().is_some())
        .on_click(c.emit.click(Msg::command(key)))
}

fn nav_place(center: f32, height: f32, glyph: f32) -> NavPlace {
    let side = space::HUGE.min(height);
    NavPlace {
        left: center - side / 2.,
        top: (height - side) / 2.,
        button: side,
        radius: radius::toolbar(),
        glyph,
    }
}

fn reload(c: &Chrome, ink: ToolbarInk, center: f32, height: f32) -> ReloadButton {
    ReloadButton {
        id: "toolbar-reload",
        tab: c.active.cloned(),
        loading: c.active.is_some_and(|tab| tab.live.loading),
        place: nav_place(center, height, type_size::title()),
        ink,
        hint: hint(c.state, "reload"),
        p: *c.p,
        emit: c.emit.clone(),
        window: c.window.id.clone(),
        focus: None,
    }
}

fn navigation(c: &Chrome, header: Header, home: bool, ink: ToolbarInk) -> Div {
    let bounds = header.nav;
    let (mut group, centers, glyph) = match (header.theme, header.narrow) {
        (BrowserTheme::Lagoon, false) => (plate(c, "theme-travel", bounds, home), [22., 61.], 16.),
        (BrowserTheme::Carbon, false) => (
            at(bounds).child(reload(c, ink, 90., bounds.h)),
            [16., 50.],
            14.,
        ),
        _ => (at(bounds), [16., 48.], 15.),
    };
    if let Some(tab) = c.active {
        let history = history_of(c.state, tab, c.host.as_ref());
        let back = back_msgs(c.state, tab, c.host.back_to_new_tab(&tab.id));
        for (id, command, direction, center) in [
            ("toolbar-back", "back", HistoryDirection::Back, centers[0]),
            (
                "toolbar-forward",
                "forward",
                HistoryDirection::Forward,
                centers[1],
            ),
        ] {
            if center >= bounds.w {
                continue;
            }
            group = group.child(HistoryButton {
                id,
                direction,
                tab: Arc::clone(tab),
                history,
                place: nav_place(center, bounds.h, glyph),
                ink,
                hint: hint(c.state, command),
                p: *c.p,
                emit: c.emit.clone(),
                host: Arc::clone(c.host),
                back: back.clone(),
                focus: None,
            });
        }
    }
    group
}

fn bookmark(c: &Chrome, ink: ToolbarInk, star: bool) -> IconButton {
    let saved = c
        .active
        .is_some_and(|tab| crate::bookmarks_bar::tab_is_bookmarked(c.state, tab));
    let icon = match (star, saved) {
        (true, true) => Icon::StarFill,
        (true, false) => Icon::Star,
        (false, true) => Icon::BookmarkFill,
        (false, false) => Icon::Bookmark,
    };
    let glyph = if star {
        type_size::body()
    } else {
        type_size::large()
    };
    let item = button(c, ink, "url-bookmark", Command::BookmarkPage, icon, glyph);
    if saved {
        item.color(c.p.accent).label(t("Edit Bookmark")).tooltip(
            with_shortcut("Edit Bookmark", hint(c.state, "bookmarkPage")),
            c.p,
        )
    } else {
        item
    }
}

fn group(c: &Chrome, header: Header, home: bool, bounds: Rect, id: &'static str) -> Div {
    match (header.theme, header.narrow) {
        (BrowserTheme::Lagoon, false) => plate(c, id, bounds, home),
        (BrowserTheme::Canoe, false) => at(bounds).when(home, |row| {
            let dark = if c.look.high_contrast {
                c.p.dark
            } else {
                crate::ntp::scene_dark(c)
            };
            let fill = hsla(header.theme.colors(dark).chrome);
            row.rounded(px(capsule(bounds.h)))
                .bg(fill.opacity(metrics::CANOE_HOME_FILL))
        }),
        _ => at(bounds),
    }
    .flex()
    .items_center()
}

fn actions(c: &Chrome, header: Header, home: bool, ink: ToolbarInk) -> Div {
    let bounds = header.actions;
    let padding = match (header.theme, header.narrow) {
        (BrowserTheme::Lagoon, false) => space::M,
        (BrowserTheme::Canoe, false) => space::S,
        _ => 0.,
    };
    let group = group(c, header, home, bounds, "theme-actions")
        .px(px(padding))
        .justify_between();
    let share = || button(c, ink, "url-share", Command::Share, Icon::Share, space::XL);
    let add = || {
        button(
            c,
            ink,
            "toolbar-new-tab",
            Command::NewTab,
            Icon::Plus,
            type_size::large(),
        )
    };
    let menu = || {
        app_menu::button(
            c.emit,
            c.p,
            Icon::Ellipsis,
            space::HUGE,
            radius::toolbar(),
            type_size::large(),
            move || point(px(bounds.right() - space::XL), px(bounds.bottom())),
        )
        .color(ink.icon)
        .fills(ink.hover, ink.pressed)
    };
    if header.narrow {
        let first = if header.theme == BrowserTheme::Canoe {
            bookmark(c, ink, false)
        } else {
            share()
        };
        return group
            .when(header.action_count >= 3, |row| row.child(first))
            .when(header.action_count >= 2, |row| row.child(add()))
            .child(menu());
    }
    match header.theme {
        BrowserTheme::Lagoon if !header.has_sidebar => {
            group.child(share()).child(add()).child(menu())
        }
        BrowserTheme::Lagoon => group.child(share()).child(add()).child(button(
            c,
            ink,
            "toolbar-tabs",
            Command::SearchTabs,
            Icon::Tabs,
            space::XL,
        )),
        BrowserTheme::Carbon => group
            .child(button(
                c,
                ink,
                "url-split",
                Command::OpenSplitPane,
                Icon::Split,
                space::XL,
            ))
            .child(crate::sidebar::header::downloads_button(
                c,
                crate::popovers::downloads::ButtonSpot::Carbon,
            ))
            .child(share())
            .child(menu()),
        BrowserTheme::Canoe => group
            .child(bookmark(c, ink, false))
            .child(share())
            .child(menu()),
    }
}

pub(crate) fn render(
    c: &Chrome<'_>,
    home: bool,
    tools: Option<&crate::fieldkit::ToolMount>,
    cx: &App,
) -> AnyElement {
    let theme = c.p.browser_theme;
    let width = c.layout.width;
    let mut header = Header::new(theme, width, c.layout.sidebar);
    let ink = ink(c, home);
    let mut row = div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(header.height))
        .child(
            window_menu::toolbar(true, None)
                .absolute()
                .left(px(header.first))
                .right_0()
                .top_0()
                .bottom_0(),
        );
    if theme != BrowserTheme::Carbon && !header.has_sidebar {
        let command = if header.narrow || theme == BrowserTheme::Canoe {
            Command::SearchTabs
        } else {
            Command::ToggleSidebar
        };
        row = row.child(
            at(Rect::new(
                89.,
                (header.height - space::HUGE) / 2.,
                space::HUGE,
                space::HUGE,
            ))
            .child(button(
                c,
                ink,
                "toolbar-sidebar",
                command,
                Icon::SidebarLeft,
                type_size::large(),
            )),
        );
    }
    if theme == BrowserTheme::Carbon && !header.narrow {
        row = row.child(
            at(Rect::new(96., 21., 1., space::XL)).bg(ink.icon.opacity(metrics::CARBON_DIVIDER)),
        );
    }
    if theme != BrowserTheme::Canoe {
        row = row.child(navigation(c, header, home, ink));
    }
    if let Some(tab) = c.active {
        let compass = if tools.is_some() { space::HUGE } else { 0. };
        let gap = if tools.is_some() { space::XS } else { 0. };
        let room = (header.extension_room() - compass - gap).max(0.);
        let buttons = toolbar::LittleExtensions::new(c, room);
        let width = compass + buttons.as_ref().map_or(0., |buttons| buttons.width() + gap);
        if width > 0. {
            let bounds = header.reserve_extensions(width);
            row = row.child(
                group(c, header, home, bounds, "theme-extension-plate")
                    .justify_center()
                    .gap(px(gap))
                    .children(
                        buttons.map(|buttons| buttons.render_in(c, tab, ink, "theme-extensions")),
                    )
                    .children(tools.map(|tools| tools.button(c.p, cx))),
            );
        }
    }
    let overview = crate::sidebar::search_tabs::is_open(c.window.id.as_str());
    if overview && (theme == BrowserTheme::Canoe || c.active.is_none()) {
        let frame = if theme == BrowserTheme::Canoe {
            at(header.field)
        } else {
            address::frame(c, header)
        };
        row = row.child(
            TextRole::TitleEmphasis
                .apply(frame)
                .debug_selector(|| "theme-overview-title".into())
                .flex()
                .items_center()
                .px(px(space::XL))
                .when(theme != BrowserTheme::Carbon, |label| {
                    label.justify_center()
                })
                .text_color(c.p.text)
                .child(t("Tabs")),
        );
    } else if (!home || overview)
        && let Some(tab) = c.active
    {
        row = if theme == BrowserTheme::Canoe {
            row.child(
                TextRole::Title
                    .apply(at(header.field))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(c.p.text)
                    .child(div().min_w_0().truncate().child(
                        if c.state.split_of(tab.id.as_str()).is_some() {
                            gpui::SharedString::new_static(t("Comparison"))
                        } else if crate::window::chrome::is_offline(c, tab) {
                            gpui::SharedString::new_static(t("Offline"))
                        } else {
                            tab_title(tab)
                        },
                    ))
                    .child(address::indicators(c, tab, ink, header.field.w).0),
            )
        } else {
            row.child(address::render(c, tab, header, ink, overview))
        };
    }
    row.child(actions(c, header, home, ink)).into_any_element()
}
