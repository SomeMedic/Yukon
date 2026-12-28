mod motion;

use super::geometry::Shelf;
use super::*;
use crate::primitives::appear::{SHIFT, SHRUNK};
use crate::primitives::presence::inert;
use crate::primitives::tokens::ShadowLevel;
use yukon_theme::layout::session_pages::{PRIVATE_TAB_ICON, PRIVATE_TAB_LABEL};
use yukon_theme::layout::{CANOE_PAGE_EDGE_ALPHA, navigation::toolbar::CANOE_DISABLED_HISTORY};

const SHELF_SHADOW: ShadowLevel = ShadowLevel {
    opacity_dark: 0.20,
    opacity_light: 0.20,
    radius: 12.,
    offset: [0., 5.],
};

const DAY_PAPER: RgbaColor = RgbaColor::hex(0xfff9ec);

fn history(c: &Chrome, shelf: Shelf, back: bool) -> IconButton {
    let (id, arrow, glyph, title) = if back {
        ("rail-back", "arrow.left", Icon::ChevronLeft, "Back")
    } else {
        ("rail-forward", "arrow.right", Icon::ArrowRight, "Forward")
    };
    let button = IconButton::new(id, glyph, c.p)
        .symbol_name(arrow)
        .square(shelf.controls, radius::toolbar())
        .glyph(if shelf.narrow { 16. } else { 17. })
        .weight(SymbolWeight::Medium)
        .color(c.p.text)
        .disabled_color(c.p.text.opacity(CANOE_DISABLED_HISTORY))
        .tooltip(title, c.p);
    let Some(tab) = c.active else {
        return button.disabled(true);
    };
    let state = nav_buttons::history_of(c.state, tab, c.host.as_ref());
    if back {
        let commands = nav_buttons::back_msgs(c.state, tab, c.host.back_to_new_tab(&tab.id));
        button
            .disabled(!state.back)
            .on_click(toolbar::send_all(c.emit, commands))
    } else {
        button
            .disabled(!state.forward)
            .on_click(c.emit.click(Msg::Forward(tab.id.clone())))
    }
}

fn reload(c: &Chrome, tab: &Tab, compact: bool) -> IconButton {
    let (glyph, title, message) = if tab.live.loading {
        (Icon::XMark, "Stop", Msg::Stop(tab.id.clone()))
    } else {
        (
            Icon::Reload,
            "Reload",
            Msg::Reload {
                tab: tab.id.clone(),
                hard: false,
            },
        )
    };
    let emit = c.emit.clone();
    let id = tab.id.clone();
    IconButton::new("rail-reload", glyph, c.p)
        .square(if compact { 24. } else { 40. }, radius::toolbar())
        .glyph(if compact { 14. } else { 16. })
        .weight(SymbolWeight::Medium)
        .color(c.p.text)
        .disabled(!toolbar::reload_enabled(tab))
        .tooltip(title, c.p)
        .on_click(c.emit.click(message))
        .on_context_menu(move |event, window, cx| {
            emit.send(
                Msg::Menu(Some((MenuTarget::Reload(id.clone()), event.position()))),
                window,
                cx,
            );
        })
}

fn address(
    c: &Chrome,
    tab: &Tab,
    shelf: Shelf,
    width: f32,
    moving: bool,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let row = tab_target(c, tab, shelf.row, shelf.row / 2., true, window, cx);
    if moving && width < shelf.inactive + shelf.controls && !shelf.private_home() {
        return row.child(
            div()
                .id("rail-url")
                .debug_selector(|| "url-field".into())
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(favicon(c, tab, shelf.icon, false, false)),
        );
    }
    let reveal = if moving && shelf.address > shelf.inactive + shelf.controls {
        let collapsed = shelf.inactive + shelf.controls;
        ((width - collapsed) / (shelf.address - collapsed)).clamp(0., 1.)
    } else {
        1.
    };
    let p = c.p;
    let mut label = toolbar::page_host_label(&tab.url);
    if crate::sidebar::search_tabs::is_open(c.window.id.as_str()) {
        label = crate::i18n::t("Tabs").to_owned();
    } else if shelf.private_home() {
        label = crate::i18n::tr("Private Tab").to_owned();
    } else if !c.state.settings.show_full_url
        && let Some(title) = crate::window::chrome::internal_title(&tab.url)
            .map(str::to_owned)
            .or_else(|| crate::window::theme_toolbar::paired_hosts(c, tab))
    {
        label = title;
    } else if tab.shows_new_tab() || c.host.new_tab_shown(&tab.id) || label.is_empty() {
        label = tab_row::shown_title(c, tab);
    } else if c.state.settings.show_full_url {
        label.push_str(&toolbar::url_trail(&tab.url, &tab.title, false, true));
    }
    let emit = c.emit.clone();
    let id = tab.id.clone();
    let text = TextRole::Title
        .apply(div())
        .when(!shelf.centered(), |text| text.flex_1())
        .min_w_0()
        .truncate()
        .text_color(p.text)
        .when(shelf.private_home(), |label| {
            label
                .text_size(px(PRIVATE_TAB_LABEL))
                .font_weight(gpui::FontWeight::MEDIUM)
        })
        .child(SharedString::from(label));
    row.when(shelf.centered(), |row| row.justify_center())
        .px(px(if shelf.small { 7. } else { 11. }))
        .gap(px(if shelf.private_home() && !shelf.narrow {
            19.
        } else if shelf.centered() {
            10.
        } else {
            8.
        }))
        .when(!shelf.private_home(), |row| {
            TabControl::backing(row, (!moving).then_some(p.row_selected))
                .child(favicon(c, tab, shelf.icon, false, true))
        })
        .when(shelf.private_home(), |row| {
            row.child(crate::primitives::icons::symbol_icon(
                "theatermasks.fill",
                Icon::Incognito,
                PRIVATE_TAB_ICON,
                p.form_accent,
            ))
        })
        .child(
            div()
                .id("rail-url")
                .when(reveal < 1., |label| label.opacity(reveal))
                .debug_selector(|| "url-field".into())
                .child(crate::window::hover_hold::toolbar_field_probe(
                    c.window.id.as_str().to_owned(),
                    tab.id.clone(),
                ))
                .when(!shelf.centered(), |label| label.flex_1())
                .min_w_0()
                .flex()
                .items_center()
                .h_full()
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    emit.open_url_bar_menu(id.clone(), event.position, window, cx);
                })
                .child(text),
        )
        .child(if shelf.narrow && toolbar::reload_enabled(tab) {
            reload(c, tab, true)
        } else {
            tab_row::close_button(c, tab)
        })
}

fn divider(p: &Palette) -> Div {
    div().flex_none().w(px(1.)).h(px(22.)).bg(p.divider)
}

fn control_slot(width: f32, full: f32) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(width))
        .h(px(full))
        .when(width < full, |slot| {
            slot.overflow_hidden().opacity(width / full)
        })
}

fn page(c: &Chrome, home: bool) -> Page {
    if private(c)
        && c.active.is_some_and(|tab| {
            tab.shows_new_tab()
                && !c.shows_extension_new_tab_page(Some(tab))
                && c.state.split_of(tab.id.as_str()).is_none()
        })
    {
        Page::PrivateHome
    } else if crate::sidebar::search_tabs::is_open(c.window.id.as_str())
        || (!c.state.settings.show_full_url
            && c.active
                .is_some_and(|tab| crate::window::chrome::internal_title(&tab.url).is_some()))
    {
        Page::Internal
    } else if home {
        Page::Home
    } else {
        Page::Web
    }
}

pub(super) fn render(
    c: &Chrome,
    home: bool,
    panel_shown: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(showing) = motion::visibility(!panel_shown, window, cx) else {
        return div().into_any_element();
    };
    let (tabs, selected) = open_tabs(c);
    let page = page(c, home);
    let narrow = c.p.browser_theme.narrow(c.layout.width);
    let shelf = Shelf::fit(c.layout.width, narrow, page, tabs.len());
    let scroll = reveal_selected(c, selected, tabs.len(), page, window, cx);
    let frame = motion::frame(shelf, selected, &tabs, window, cx);
    let p = c.p;
    let shelf = frame.shelf;
    let moving = !frame.slots.is_empty();
    let reveal = frame.marker.map_or(1., |marker| marker.opacity);
    let mut previous_end = 0.;
    let cells = tabs.iter().enumerate().filter_map(|(index, id)| {
        let tab = c.state.tab(id.as_str())?;
        let active = c.is_active(&tab.id);
        let (width, gap, opacity) = if let Some(slot) = frame.slots.get(index) {
            let gap = (slot.left - previous_end).max(0.);
            previous_end = slot.left + slot.width;
            (slot.width, gap, slot.opacity)
        } else {
            (
                if active {
                    shelf.address
                } else {
                    shelf.inactive
                },
                if index == 0 { 0. } else { shelf.spacing },
                1.,
            )
        };
        let row = if active {
            address(c, tab, shelf, width, moving, window, cx)
        } else {
            tab_target(c, tab, shelf.row, shelf.row / 2., false, window, cx)
                .justify_center()
                .map(|row| {
                    TabControl::backing(row, c.is_selected(&tab.id).then_some(p.row_selected))
                })
                .child(
                    favicon(c, tab, shelf.icon, false, false)
                        .when(width > shelf.inactive, |icon| {
                            icon.right(px((width - shelf.inactive) / 2.))
                        }),
                )
        };
        Some(
            row.w(px(width))
                .ml(px(gap))
                .when(moving, |row| row.overflow_hidden().opacity(opacity))
                .when(active && reveal < 1., |row| {
                    row.opacity(reveal).scale(SHRUNK + (1. - SHRUNK) * reveal)
                }),
        )
    });
    let tabs = div()
        .id("canoe-tabs")
        .role(Role::TabList)
        .debug_selector(|| "rail-tabs".into())
        .flex_none()
        .w(px(shelf.visible))
        .h(px(shelf.row))
        .flex()
        .items_center()
        .overflow_x_scroll()
        .track_scroll(&scroll)
        .children(cells);
    let paper = if p.dark || shelf.narrow || shelf.private_home() {
        p.panel
    } else {
        ink(DAY_PAPER)
    };
    let sliding = frame.marker.filter(|_| moving && !shelf.private_home());
    let bar = div()
        .id("canoe-shelf")
        .absolute()
        .left(px(shelf.left))
        .bottom(px(shelf.bottom - (1. - showing.shown) * SHIFT * 3.))
        .when(showing.shown < 1., |bar| {
            bar.opacity_group()
                .opacity(showing.shown)
                .scale(SHRUNK + (1. - SHRUNK) * showing.shown)
        })
        .w(px(shelf.width))
        .h(px(shelf.height))
        .flex()
        .items_center()
        .px(px(shelf.side))
        .rounded(px(shelf.corner))
        .bg(paper)
        .border_1()
        .border_color(p.text.opacity(CANOE_PAGE_EDGE_ALPHA))
        .when(!shelf.narrow && !shelf.private_home(), |bar| {
            bar.shadow(tokens::shadows(&SHELF_SHADOW, p.dark))
        })
        .child(history(c, shelf, true))
        .child(history(c, shelf, false))
        .when(frame.reload > 0., |bar| {
            let slot = control_slot(frame.reload, shelf.controls);
            bar.child(if shelf.reload() {
                slot.children(c.active.map(|tab| reload(c, tab, false)))
            } else {
                slot
            })
        })
        .when(!shelf.narrow, |bar| {
            bar.child(divider(p).ml(px(tokens::space::M)))
        })
        .child(
            div()
                .relative()
                .flex_none()
                .mx(px(shelf.gutter))
                .children(sliding.map(|slot| {
                    TabControl::backing(
                        div()
                            .absolute()
                            .left(px(slot.left))
                            .w(px(slot.width))
                            .h(px(shelf.row))
                            .rounded(px(shelf.row / 2.)),
                        p.row_selected,
                    )
                }))
                .child(tabs),
        )
        .when(!shelf.narrow, |bar| {
            bar.child(divider(p).mr(px(tokens::space::M)))
        })
        .child(plus(c, shelf.controls))
        .when(frame.overview > 0., |bar| {
            bar.child(
                control_slot(frame.overview, shelf.controls).when(shelf.overview, |slot| {
                    slot.child(all_tabs(c, shelf.controls))
                }),
            )
        });
    if showing.leaving {
        inert(bar)
    } else {
        bar.into_any_element()
    }
}
