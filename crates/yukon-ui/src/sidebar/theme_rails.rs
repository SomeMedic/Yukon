mod canoe;
mod geometry;
mod interaction;

#[cfg(all(test, target_os = "macos"))]
mod tests;

use std::cell::Cell;

use crate::content::{nav_buttons, toolbar};
use crate::icon_picker::symbols::SymbolWeight;
use crate::look::Palette;
use crate::msg::{MenuTarget, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    IconButton, TabControl, focus_ring, keyboard_focus, keyboard_only, tooltip,
};
use crate::primitives::favicon::{render_favicon, resolve_listed_favicon, tab_favicon_of};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::theme_bridge::hsla as ink;
use crate::primitives::tokens::{self, ShadowLevel, radius, typography::TextRole};
use crate::scale::px;
use crate::sidebar::{row_look, tab_row};
use crate::window::chrome::{Chrome, TabDrag, TabDragGhost, tab_title};
use geometry::{Page, Rail, Shelf};
use gpui::{
    AnyElement, App, Div, IntoElement, MouseButton, ParentElement, ScrollHandle, SharedString,
    Stateful, Styled, Window, div, prelude::*,
};
use yukon_state::{
    TabId,
    commands::Command,
    tabs::{SecurityState, Tab},
    windows::{Popover, WindowKind},
};
use yukon_theme::layout::session_pages::{PRIVATE_TAB_ICON, PRIVATE_TAB_LABEL};
use yukon_theme::{BrowserTheme, RgbaColor};

const ACTIVE_CARBON: RgbaColor = RgbaColor::WHITE;
const ACTIVE_INK: RgbaColor = RgbaColor::BLACK;
const PROFILE_START: RgbaColor = RgbaColor::hex(0x86b9ff);
const PROFILE_END: RgbaColor = RgbaColor::hex(0x4275da);

pub(crate) fn render(c: &Chrome<'_>, home: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = c.p.browser_theme;
    let mut tabs = c.sections.ordered_open_tabs();
    if let Some(active) = c.active
        && !active.live.peek
        && !tabs.contains(&active.id)
    {
        tabs.push(active.id.clone());
    }
    let narrow = theme.narrow(c.layout.width);
    let selected = tabs.iter().position(|id| c.is_active(id));
    match theme {
        BrowserTheme::Carbon => {
            let scroll = reveal_selected(c, selected, tabs.len(), Page::Web, window, cx);
            let [width, top, _, _] = theme.insets(c.layout.width);
            let rail = Rail::fit(width, top, c.layout.height, narrow, tabs.len());
            let marker = if narrow {
                0.
            } else {
                interaction::marker(selected, tabs.len(), window, cx) * (rail.row + rail.gap)
            };
            carbon(c, rail, &tabs, scroll, marker, window, cx)
        }
        BrowserTheme::Canoe => {
            let page = if private(c)
                && c.active.is_some_and(|tab| {
                    tab.shows_new_tab()
                        && !c.shows_extension_new_tab_page(Some(tab))
                        && c.state.split_of(tab.id.as_str()).is_none()
                }) {
                Page::PrivateHome
            } else if crate::sidebar::search_tabs::is_open(c.window.id.as_str())
                || (!c.state.settings.show_full_url
                    && c.active.is_some_and(|tab| {
                        crate::window::chrome::internal_title(&tab.url).is_some()
                    }))
            {
                Page::Internal
            } else if home {
                Page::Home
            } else {
                Page::Web
            };
            let shelf = Shelf::fit(c.layout.width, narrow, page, tabs.len());
            let scroll = reveal_selected(c, selected, tabs.len(), page, window, cx);
            canoe::render(c, shelf, &tabs, scroll, window, cx)
        }
        BrowserTheme::Lagoon => div().into_any_element(),
    }
}

fn reveal_selected(
    c: &Chrome,
    selected: Option<usize>,
    count: usize,
    page: Page,
    window: &mut Window,
    cx: &mut App,
) -> ScrollHandle {
    let key = (
        c.p.browser_theme,
        page,
        c.layout.width,
        c.layout.height,
        selected,
        count,
    );
    let memory = window.use_keyed_state("theme-rail-position", cx, |_, _| {
        (ScrollHandle::new(), Cell::new(None))
    });
    let (handle, previous) = memory.read(cx);
    if previous.replace(Some(key)) != Some(key)
        && let Some(index) = selected
    {
        handle.scroll_to_item(index);
    }
    handle.clone()
}

fn action(
    c: &Chrome,
    id: &'static str,
    glyph: Icon,
    size: f32,
    side: f32,
    command: Command,
) -> IconButton {
    let title = command.title(None);
    let tip = crate::keybindings::hint(c.state, command.id())
        .map_or_else(|| title.to_owned(), |keys| format!("{title} {keys}"));
    let emit = c.emit.clone();
    IconButton::new(id, glyph, c.p)
        .selector(id)
        .square(side, radius::toolbar())
        .glyph(size)
        .weight(SymbolWeight::Medium)
        .color(if c.p.browser_theme == BrowserTheme::Carbon {
            c.p.text_secondary
        } else {
            c.p.text
        })
        .label(title)
        .tooltip(tip, c.p)
        .on_click(move |event, window, cx| {
            let id = if command == Command::NewTab && event.modifiers().alt {
                "openSplitPane"
            } else {
                command.id()
            };
            emit.send(Msg::command(id), window, cx)
        })
}

fn plus(c: &Chrome, side: f32) -> Div {
    let emit = c.emit.clone();
    let button = action(
        c,
        "rail-new-tab",
        Icon::Plus,
        if side < 30. { 17. } else { 18. },
        side,
        Command::NewTab,
    )
    .on_context_menu(move |event, window, cx| {
        emit.send(
            Msg::Menu(Some((MenuTarget::NewTab, event.position()))),
            window,
            cx,
        );
    });
    let drop_emit = c.emit.clone();
    div()
        .flex_none()
        .child(button)
        .on_drop(move |drag: &TabDrag, window, cx| {
            drop_emit.send(
                Msg::DropTab {
                    tab: drag.dragged().clone(),
                    before: None,
                    group: None,
                    pin: None,
                },
                window,
                cx,
            );
        })
}

fn all_tabs(c: &Chrome, side: f32) -> IconButton {
    action(
        c,
        "rail-overview",
        Icon::Grid,
        17.,
        side,
        Command::SearchTabs,
    )
}

fn private(c: &Chrome) -> bool {
    c.window.profile_id.is_incognito() || c.window.kind == WindowKind::Incognito
}

fn profile(c: &Chrome, rail: Rail, window: &mut Window, cx: &mut App) -> AnyElement {
    let p = c.p;
    let side = rail.avatar;
    let private = private(c);
    let portrait = rail.narrow && !private && !c.look.high_contrast;
    let title = if private {
        "Incognito"
    } else {
        "Switch between profiles"
    };
    let emit = c.emit.clone();
    let name = c
        .state
        .profile(c.window.profile_id.as_str())
        .map_or("", |profile| profile.name.as_str());
    let initial = name
        .trim()
        .chars()
        .next()
        .unwrap_or('Y')
        .to_uppercase()
        .to_string();
    let avatar = TabControl::action("rail-profile", title, side, side / 2.)
        .w(px(side))
        .justify_center()
        .flex_none()
        .map(|button| {
            if portrait {
                button.bg(gpui::linear_gradient(
                    135.,
                    gpui::linear_color_stop(ink(PROFILE_START), 0.),
                    gpui::linear_color_stop(ink(PROFILE_END), 1.),
                ))
            } else {
                TabControl::backing(button, p.row_selected)
            }
        })
        .tooltip(tooltip(title.into(), p));
    if private {
        return avatar
            .child(icon(Icon::Incognito, 16., p.text))
            .into_any_element();
    }
    let focus = keyboard_focus(&"rail-profile".into(), true, window, cx);
    let avatar = interaction::surface(avatar, &"rail-profile".into(), side / 2., p, window, cx);
    keyboard_only(avatar, &focus)
        .when(focus.is_focused(window), |row| {
            row.child(focus_ring(p.form_accent, side / 2., false))
        })
        .child(
            TextRole::Label
                .apply(div())
                .font_weight(if portrait {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::SEMIBOLD
                })
                .text_size(px(if portrait { side * 0.49 } else { 14. }))
                .text_color(if portrait {
                    ink(RgbaColor::WHITE)
                } else {
                    p.text
                })
                .child(initial),
        )
        .on_click(move |event, window, cx| {
            emit.send(
                Msg::Menu(Some((MenuTarget::Profile, event.position()))),
                window,
                cx,
            );
        })
        .into_any_element()
}

fn tab_target(
    c: &Chrome,
    tab: &Tab,
    size: f32,
    corner: f32,
    address: bool,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let title = tab_title(tab);
    let active = c.is_active(&tab.id);
    let id = tab.id.clone();
    let pick = c.emit.clone();
    let menu = c.emit.clone();
    let menu_id = id.clone();
    let drop_emit = c.emit.clone();
    let before = id.clone();
    let selector = id.clone();
    let key = tab_row::row_id("rail-tab", id.as_str());
    let frame = TabControl::frame(key.clone(), size, corner)
        .relative()
        .flex_none()
        .a11y_raw(Role::Tab, title.clone())
        .aria_selected(active || c.is_selected(&id))
        .debug_selector(move || format!("rail-tab:{}", selector.as_str()))
        .tooltip(tooltip(title, c.p))
        .on_mouse_down(
            MouseButton::Middle,
            c.emit.on(Msg::MiddlePressTab(id.clone())),
        )
        .on_mouse_up(
            MouseButton::Middle,
            c.emit.on(Msg::MiddleReleaseTab {
                tab: id.clone(),
                direct_close: false,
            }),
        )
        .on_mouse_up_out(
            MouseButton::Middle,
            c.emit.on(Msg::MiddleCancelTab(id.clone())),
        )
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            menu.send(
                Msg::Menu(Some((MenuTarget::Tab(menu_id.clone()), event.position))),
                window,
                cx,
            )
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            let mods = event.modifiers();
            let toggle = crate::keybindings::primary_held(&mods);
            let msg = if address && !toggle && !mods.shift {
                Msg::OPEN_COMMAND_BAR
            } else if mods.alt && mods.shift && !toggle {
                Msg::PickTabIntoGroup(id.clone())
            } else {
                Msg::PickTab {
                    tab: id.clone(),
                    toggle,
                    range: mods.shift,
                }
            };
            pick.send(msg, window, cx)
        })
        .on_drag(tab_row::drag_payload(c, tab), |drag, _, _, cx| {
            cx.new(|_| TabDragGhost::new(drag.clone()))
        })
        .on_drop(move |drag: &TabDrag, window, cx| {
            if drag.dragged() != &before {
                drop_emit.send(
                    Msg::DropTab {
                        tab: drag.dragged().clone(),
                        before: Some(before.clone()),
                        group: None,
                        pin: None,
                    },
                    window,
                    cx,
                )
            }
        });
    let frame = interaction::surface(frame, &key, corner, c.p, window, cx);
    if !active {
        return frame;
    }
    let focus = keyboard_focus(&"rail-active-tab".into(), true, window, cx);
    let move_focus = c.emit.clone();
    let vertical = c.p.browser_theme == BrowserTheme::Carbon;
    keyboard_only(frame, &focus)
        .when(focus.is_focused(window), |row| {
            row.child(focus_ring(c.p.form_accent, corner, false))
        })
        .on_key_down(move |event, window, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let next = match (vertical, event.keystroke.key.as_str()) {
                (true, "up") | (false, "left") => Command::PreviousTab,
                (true, "down") | (false, "right") => Command::NextTab,
                _ => return,
            };
            cx.stop_propagation();
            move_focus.send(Msg::command(next.id()), window, cx);
        })
}

fn favicon(c: &Chrome, tab: &Tab, side: f32, white_tile: bool, address: bool) -> Div {
    let mut p = *c.p;
    if white_tile {
        p.dark = false;
        p.text = ink(ACTIVE_INK);
        p.text_secondary = p.text;
    }
    let muted = yukon_state::mute::mute_state(c.state, tab).is_some();
    let controls = address
        && !c.host.new_tab_shown(&tab.id)
        && (tab.url.starts_with("https://") || tab.url.starts_with("http://"));
    let warning = controls
        && matches!(
            tab.live.security,
            SecurityState::Insecure | SecurityState::Dangerous
        );
    div()
        .relative()
        .flex_none()
        .size(px(side))
        .when(!warning, |wrap| {
            let face = if white_tile && c.p.dark {
                resolve_listed_favicon(tab, tab_favicon_of(tab), c.host.as_ref())
            } else {
                c.favicon(tab)
            };
            if matches!(face, crate::primitives::favicon::Favicon::NewTab) {
                wrap.child(gpui::img(crate::ntp::yukon_logo()).size(px(side)))
            } else if let Some(mark) = row_look::visible_mark(&face, side, &p, p.dark) {
                wrap.child(mark)
            } else {
                wrap.when(!white_tile && p.dark, |wrap| {
                    let lift = row_look::favicon_lift(c.look, &face);
                    wrap.children(row_look::favicon_chip(&lift, side))
                })
                .child(render_favicon(&face, side, &p))
            }
        })
        .when(controls, |wrap| {
            let glyph = if warning {
                Icon::ExclamationCircleFill
            } else {
                Icon::Sliders
            };
            let title = if warning {
                "Not secure"
            } else {
                "Site Controls"
            };
            let button = IconButton::new("url-site-controls", glyph, &p)
                .square(side, radius::control())
                .glyph(side)
                .color(if warning {
                    p.destructive
                } else {
                    ink(RgbaColor::TRANSPARENT)
                })
                .tooltip(title, &p);
            wrap.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(crate::window::hover_hold::single_site_button_probe(
                        c.window.id.as_str().to_owned(),
                        tab.id.clone(),
                    ))
                    .child(toolbar::toolbar_popover_button(
                        c,
                        &tab.id,
                        Popover::SiteControls,
                        "url-site-controls",
                        button,
                    )),
            )
        })
        .when(
            c.state.settings.show_tab_audio_icon && (tab.live.audible || muted),
            |wrap| {
                let glyph = if muted {
                    Icon::SpeakerSlash
                } else {
                    Icon::Speaker
                };
                let badge = tab_row::speaker_badge(
                    c,
                    tab,
                    tab_row::SpeakerBadge {
                        id: "rail-mute",
                        size: (16., 16.),
                        radius: radius::control(),
                        backing: Some(if white_tile {
                            ink(ACTIVE_CARBON)
                        } else {
                            p.panel
                        }),
                    },
                    icon(glyph, 12., p.text).into_any_element(),
                );
                wrap.child(badge.absolute().right(px(-7.)).bottom(px(-7.)))
            },
        )
}

fn carbon(
    c: &Chrome,
    rail: Rail,
    tabs: &[TabId],
    scroll: ScrollHandle,
    marker: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let icons = tabs
        .iter()
        .filter_map(|id| c.state.tab(id.as_str()))
        .map(|tab| {
            let selected = c.is_active(&tab.id);
            let white = selected && !rail.narrow;
            let tile = tab_target(c, tab, rail.row, rail.corner, false, window, cx)
                .w(px(rail.row))
                .justify_center()
                .map(|tile| {
                    let fill = if white {
                        Some(ink(ACTIVE_CARBON))
                    } else {
                        (selected || c.is_selected(&tab.id)).then_some(c.p.row_selected)
                    };
                    TabControl::backing(tile, fill)
                })
                .child(favicon(c, tab, rail.icon, white, false));
            div()
                .flex_none()
                .relative()
                .w_full()
                .h(px(rail.row))
                .flex()
                .justify_center()
                .child(tile)
                .when(white, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left(px(1.))
                            .top(px((rail.row - 21.) / 2. + marker))
                            .w(px(3.))
                            .h(px(21.))
                            .rounded_full()
                            .bg(c.p.text),
                    )
                })
        });
    let list = div()
        .id("carbon-tabs")
        .role(Role::TabList)
        .debug_selector(|| "rail-tabs".into())
        .w_full()
        .h(px(rail.list_height))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(rail.gap))
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .children(icons);
    div()
        .id("carbon-rail")
        .absolute()
        .left_0()
        .top(px(rail.top))
        .bottom(px(rail.bottom))
        .w(px(rail.width))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(rail.gap))
        .child(all_tabs(c, rail.button))
        .when(!rail.narrow, |column| {
            column.child(
                div()
                    .flex_none()
                    .w(px(25.))
                    .h(px(tokens::THICK_HAIRLINE))
                    .mb(px(tokens::THICK_HAIRLINE))
                    .bg(c.p.divider),
            )
        })
        .child(list)
        .child(plus(c, rail.plus))
        .child(div().flex_1())
        .when(rail.actions.bookmarks, |column| {
            column.child(action(
                c,
                "rail-bookmarks",
                Icon::Bookmark,
                17.,
                rail.tools,
                Command::ManageBookmarks,
            ))
        })
        .when(rail.actions.history, |column| {
            column.child(action(
                c,
                "rail-history",
                Icon::Clock,
                17.,
                rail.tools,
                Command::ShowHistory,
            ))
        })
        .when(rail.actions.settings, |column| {
            column.child(action(
                c,
                "rail-settings",
                Icon::Sliders,
                17.,
                rail.tools,
                Command::OpenSettings,
            ))
        })
        .child(profile(c, rail, window, cx))
        .into_any_element()
}
