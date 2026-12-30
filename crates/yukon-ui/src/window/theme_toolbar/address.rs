use gpui::{AnyElement, Div, ElementId, FontWeight, MouseButton, SharedString, div, prelude::*};
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::windows::Popover;
use yukon_theme::BrowserTheme;
use yukon_theme::layout::navigation::toolbar as metrics;

use super::{Header, at, bookmark, plate, reload};
use crate::content::load_fill::{FieldLoadFill, Pace};
use crate::content::toolbar::{self, ToolbarInk, toolbar_popover_button};
use crate::msg::Msg;
use crate::primitives::controls::{IconButton, PushButton};
use crate::primitives::favicon::render_favicon;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{icon_size, radius, space, type_size};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::hover_hold;

fn control(c: &Chrome, id: &'static str, glyph: Icon, ink: ToolbarInk, size: f32) -> IconButton {
    IconButton::new(id, glyph, c.p)
        .selector(id)
        .square(space::HUGE, radius::toolbar())
        .glyph(size)
        .color(ink.icon)
        .fills(ink.hover, ink.pressed)
}

pub(super) fn indicators(c: &Chrome, tab: &Tab, ink: ToolbarInk, width: f32) -> (Div, bool) {
    let capture = c.host.media_access(&tab.id);
    let blocked = !crate::site::render::site_page_of(c, tab).popups.is_empty();
    let count = usize::from(capture.any()) + usize::from(blocked);
    let compact = width < (3 + count) as f32 * space::HUGE + space::M;
    let side = if compact { space::XXXL } else { space::HUGE };
    let buttons = div()
        .flex_none()
        .flex()
        .items_center()
        .when(capture.any(), |group| {
            let glyph = toolbar::capture_icon(capture.camera, capture.screen);
            group.child(toolbar_popover_button(
                c,
                &tab.id,
                Popover::SiteControls,
                "url-capture",
                control(c, "url-capture", glyph, ink, icon_size::XL)
                    .square(side, radius::toolbar())
                    .color(c.p.destructive)
                    .symbol_name(toolbar::capture_symbol(capture.camera, capture.screen))
                    .tooltip(
                        toolbar::capture_tooltip(
                            capture.camera,
                            capture.microphone,
                            capture.screen,
                        ),
                        c.p,
                    ),
            ))
        })
        .when(blocked, |group| {
            group.child(toolbar_popover_button(
                c,
                &tab.id,
                Popover::BlockedPopups,
                "url-popups",
                control(c, "url-popups", Icon::PopupBlocked, ink, icon_size::XL)
                    .square(side, radius::toolbar())
                    .tooltip(toolbar::BLOCKED_POPUPS, c.p),
            ))
        });
    (buttons, compact)
}

fn site(c: &Chrome, tab: &Tab, header: Header, ink: ToolbarInk, overview: bool) -> Div {
    let warning = matches!(
        tab.live.security,
        SecurityState::Insecure | SecurityState::Dangerous
    );
    let carbon = header.theme == BrowserTheme::Carbon && !header.narrow;
    let (symbol, glyph, label, shade) = if warning {
        (
            "lock.trianglebadge.exclamationmark",
            Icon::LockWarning,
            "Connection is not secure",
            c.p.destructive,
        )
    } else if header.narrow {
        if secure(tab) {
            ("lock.fill", Icon::LockFill, "Site Controls", ink.icon)
        } else {
            (
                "slider.horizontal.3",
                Icon::Sliders,
                "Site Controls",
                ink.icon,
            )
        }
    } else {
        (
            "textformat.size",
            Icon::TextFormat,
            "Site Controls",
            ink.icon,
        )
    };
    let favicon = carbon && !warning;
    let side = if header.narrow && header.field.w < 4. * space::HUGE {
        space::XXXL
    } else {
        space::HUGE
    };
    let button = control(
        c,
        "url-site-controls",
        glyph,
        ink,
        if header.narrow {
            icon_size::M
        } else {
            type_size::title()
        },
    )
    .square(side, radius::toolbar())
    .observed_control(crate::press_telemetry::dead_click::SITE_CONTROLS)
    .symbol_name(symbol)
    .color(if favicon { shade.alpha(0.) } else { shade })
    .tooltip(label, c.p)
    .toggled((c.window.chrome.popover == Some(Popover::SiteControls)).then_some(ink.pressed));
    div()
        .relative()
        .flex_none()
        .size(px(side))
        .child(hover_hold::single_site_button_probe(
            c.window.id.as_str().to_owned(),
            tab.id.clone(),
        ))
        .when(favicon, |cell| {
            cell.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if overview {
                        gpui::img(crate::ntp::yukon_logo())
                            .size(px(type_size::title()))
                            .into_any_element()
                    } else {
                        render_favicon(&c.favicon(tab), type_size::title(), c.p)
                    }),
            )
        })
        .child(toolbar_popover_button(
            c,
            &tab.id,
            Popover::SiteControls,
            "url-site-controls",
            button,
        ))
}

fn secure(tab: &Tab) -> bool {
    tab.live.security == SecurityState::Secure && tab.url.starts_with("https://")
}

pub(crate) fn paired_hosts(c: &Chrome, tab: &Tab) -> Option<String> {
    let split = c.state.split_of(tab.id.as_str())?;
    let ids = split.tab_ids();
    let [left, right] = ids.as_slice() else {
        return None;
    };
    let label = |id: &yukon_state::TabId| {
        let pane = c.state.tab(id.as_str())?;
        secure(pane).then(|| toolbar::page_host_label(&pane.url))
    };
    Some(format!("{}  /  {}", label(left)?, label(right)?))
}

fn field(c: &Chrome, tab: &Tab, header: Header, ink: ToolbarInk) -> AnyElement {
    let emit = c.emit.clone();
    let menu = c.emit.clone();
    let tab_id = tab.id.clone();
    let hovered = hover_hold::address_field_hovered(c);
    let full = c.state.settings.show_full_url;
    let compact_label = if hovered || full {
        None
    } else {
        super::super::chrome::internal_title(&tab.url)
            .map(str::to_owned)
            .or_else(|| paired_hosts(c, tab))
    };
    let (title, trail) = match compact_label {
        Some(title) => (title, String::new()),
        None => (
            toolbar::page_host_label(&tab.url),
            toolbar::url_trail(&tab.url, &tab.title, hovered, full),
        ),
    };
    let centered = header.theme == BrowserTheme::Lagoon && !header.narrow;
    let label = PushButton::target("url-field", "Edit Address")
        .aria_value(tab.url.clone())
        .debug_selector(|| "url-field".into())
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .when(centered, |row| row.justify_center())
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px((type_size::title() + type_size::body()) / 2.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink.text)
        .cursor_pointer()
        .on_hover(move |hovered, window, cx| emit.send(Msg::UrlHover(*hovered), window, cx))
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            menu.open_url_bar_menu(tab_id.clone(), event.position, window, cx);
        })
        .when(centered && secure(tab), |row| {
            row.child(div().mr(px(space::L)).flex_none().child(icon(
                Icon::LockFill,
                icon_size::M,
                ink.text.opacity(metrics::SECURITY_ICON),
            )))
        })
        .child(
            div()
                .flex_none()
                .max_w_full()
                .truncate()
                .child(SharedString::from(title)),
        )
        .when(!trail.is_empty(), |row| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ink.secondary)
                    .debug_selector(|| "url-trail-shown".into())
                    .child(SharedString::from(trail)),
            )
        });
    c.ui.address_press
        .drags_window(label, c.emit.click(Msg::OPEN_COMMAND_BAR))
        .into_any_element()
}

pub(super) fn frame(c: &Chrome, header: Header) -> Div {
    let rect = header.field;
    if header.theme == BrowserTheme::Lagoon {
        plate(c, "theme-address", rect, false)
    } else {
        at(rect)
            .rounded(px(header.corner))
            .bg(c.p.text.opacity(metrics::address_fill(header.narrow)))
            .border_1()
            .border_color(if c.look.high_contrast {
                c.p.divider
            } else {
                c.p.text.opacity(metrics::ADDRESS_EDGE)
            })
    }
}

pub(super) fn render(
    c: &Chrome,
    tab: &Tab,
    header: Header,
    ink: ToolbarInk,
    overview: bool,
) -> Div {
    let rect = header.field;
    let (indicators, compact) = indicators(c, tab, ink, rect.w);
    frame(c, header)
        .flex()
        .items_center()
        .px(px(if header.narrow && rect.w < 4. * space::HUGE {
            space::XXS
        } else if header.theme == BrowserTheme::Lagoon && !header.narrow {
            space::M
        } else {
            space::S
        }))
        .child(hover_hold::toolbar_field_probe(
            c.window.id.as_str().to_owned(),
            tab.id.clone(),
        ))
        .child(FieldLoadFill {
            id: ElementId::Name(SharedString::from(format!("field-load:{}", tab.id))),
            loading: tab.live.loading,
            progress: tab.live.progress,
            pace: Pace::Page {
                navigation: tab.page.nav_seq,
            },
            width: rect.w,
            height: rect.h,
            colors: toolbar::field_load_colors(c),
            radius: header.corner,
        })
        .child(site(c, tab, header, ink, overview))
        .child(if overview {
            div()
                .debug_selector(|| "theme-overview-title".into())
                .flex_1()
                .min_w_0()
                .truncate()
                .when(header.theme == BrowserTheme::Lagoon, |title| {
                    title.text_center()
                })
                .text_color(ink.text)
                .text_size(px((type_size::title() + type_size::body()) / 2.))
                .font_weight(FontWeight::MEDIUM)
                .child(crate::i18n::t("Tabs"))
                .into_any_element()
        } else {
            field(c, tab, header, ink)
        })
        .child(indicators)
        .when(!compact, |row| {
            if header.theme == BrowserTheme::Carbon && !header.narrow {
                row.child(bookmark(c, ink, true))
            } else {
                row.child(
                    div()
                        .relative()
                        .flex_none()
                        .size(px(space::HUGE))
                        .child(reload(c, ink, space::XL, space::HUGE)),
                )
            }
        })
}
