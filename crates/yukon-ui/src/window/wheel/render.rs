use super::{BrowserWindowView, Session};
use crate::i18n::t;
use crate::keybindings::Dismiss;
use crate::look::Palette;
use crate::primitives::controls::{IconButton, PushButton};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{space, typography::TextRole};
use crate::scale::{logical_point, logical_size, px};
use crate::window::overlay_layers::POPOVER_PRIORITY;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div, prelude::*,
};
use std::f32::consts::TAU;
use yukon_state::commands::Command;
use yukon_theme::tokens::popover_width;

pub(super) const COUNT: usize = 8;
const ORBIT: f32 = 0.71;
const HUB: f32 = 0.48;

pub(super) struct Item {
    pub(super) command: Command,
    glyph: Icon,
    label: &'static str,
}

fn item(command: Command, glyph: Icon, label: &'static str) -> Item {
    Item {
        command,
        glyph,
        label,
    }
}

pub(super) fn commands(web: bool) -> [Item; COUNT] {
    [
        item(Command::NewTab, Icon::Plus, t("New Tab")),
        item(Command::SearchTabs, Icon::Tabs, t("Search Tabs")),
        if web {
            item(Command::CopyUrl, Icon::Link, t("Copy URL"))
        } else {
            item(Command::FocusCommandBar, Icon::Search, t("Search"))
        },
        if web {
            item(Command::BookmarkPage, Icon::Bookmark, t("Add Bookmark"))
        } else {
            item(Command::ManageBookmarks, Icon::Bookmark, t("Bookmarks"))
        },
        item(Command::Downloads, Icon::Download, t("Downloads")),
        item(Command::ShowHistory, Icon::History, t("History")),
        if web {
            item(Command::FindInPage, Icon::Search, t("Find on Page"))
        } else {
            item(Command::OpenSettings, Icon::Gear, t("Settings"))
        },
        if web {
            item(Command::Reload, Icon::Reload, t("Refresh"))
        } else {
            item(Command::NewWindow, Icon::AddWindow, t("New Window"))
        },
    ]
}

#[derive(Clone, Copy)]
pub(super) struct Geometry {
    pub(super) center: (f32, f32),
    pub(super) radius: f32,
}

impl Geometry {
    pub(super) fn fit(anchor: Option<(f32, f32)>, (w, h): (f32, f32)) -> Self {
        let half = w.min(h).max(0.) * 0.5;
        let inset = space::L.min(half * 0.1);
        let radius = (half - inset).min(popover_width::S * 0.5);
        let margin = radius + inset;
        let axis = |value: Option<f32>, bound: f32| {
            value
                .filter(|v| v.is_finite())
                .unwrap_or(bound * 0.5)
                .clamp(margin, (bound - margin).max(margin))
        };
        Self {
            center: (axis(anchor.map(|p| p.0), w), axis(anchor.map(|p| p.1), h)),
            radius,
        }
    }

    pub(super) fn point(self, index: usize) -> (f32, f32) {
        let (sin, cos) = (TAU * index as f32 / COUNT as f32).sin_cos();
        let orbit = self.radius * ORBIT;
        (self.center.0 + orbit * sin, self.center.1 - orbit * cos)
    }

    pub(super) fn sector(self, (x, y): (f32, f32)) -> Option<usize> {
        let dx = x - self.center.0;
        let dy = y - self.center.1;
        let distance = dx.hypot(dy);
        if distance <= self.radius * HUB || distance > self.radius {
            return None;
        }
        let angle = dx.atan2(-dy).rem_euclid(TAU);
        Some((angle * COUNT as f32 / TAU).round() as usize % COUNT)
    }
}

fn center(p: &Palette, g: Geometry, selected: Option<&Item>) -> impl IntoElement + use<> {
    let radius = g.radius * HUB;
    let label = selected.map_or_else(|| t("Command wheel"), |item| item.label);
    let primary = selected.map_or(Icon::Compass, |item| item.glyph);
    div()
        .absolute()
        .top(px(g.radius - radius))
        .left(px(g.radius - radius))
        .size(px(2. * radius))
        .rounded_full()
        .bg(p.card)
        .border_1()
        .border_color(p.hairline)
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .gap(px(space::S))
        .child(icon(primary, space::XXXL.min(radius * 0.45), p.accent))
        .when(radius >= 48., |body| {
            body.child(
                TextRole::SupportingStrong
                    .apply(div())
                    .w(px(1.7 * radius))
                    .text_center()
                    .text_color(p.text)
                    .child(label),
            )
            .child(
                TextRole::Caption
                    .apply(div())
                    .text_color(p.text_secondary)
                    .child(if selected.is_some() {
                        "↵"
                    } else {
                        "← →   ·   1–8"
                    }),
            )
        })
}

fn dismiss(
    view: &mut BrowserWindowView,
    _: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<BrowserWindowView>,
) {
    cx.stop_propagation();
    view.wheel_finish(None, window, cx);
}

fn button(
    p: &Palette,
    g: Geometry,
    index: usize,
    item: Item,
    selected: bool,
    cx: &Context<BrowserWindowView>,
) -> impl IntoElement + use<> {
    let (x, y) = g.point(index);
    let side = g.radius * 0.36;
    let (fill, ink) = if selected {
        (p.accent, p.on_accent)
    } else {
        (p.card, p.text)
    };
    IconButton::floating_toolbar_surface(
        ("command-wheel-item", index),
        item.label,
        side,
        selected,
        false,
        p,
    )
    .absolute()
    .left(px(x - g.center.0 + g.radius - side * 0.5))
    .top(px(y - g.center.1 + g.radius - side * 0.5))
    .cursor_pointer()
    .aria_selected(selected)
    .debug_selector(move || format!("command-wheel-item-{index}"))
    .occlude()
    .on_mouse_move(cx.listener(move |view, _, _, cx| view.wheel_select(Some(index), cx)))
    .on_mouse_down(MouseButton::Right, cx.listener(dismiss))
    .on_click(cx.listener(move |view, _, window, cx| {
        cx.stop_propagation();
        view.wheel_finish(Some(index), window, cx);
    }))
    .child(
        div()
            .size(px(if selected { side } else { side * 0.9 }))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(fill)
            .border_1()
            .border_color(if selected { p.accent } else { p.hairline })
            .child(icon(item.glyph, space::XXL.min(side * 0.46), ink)),
    )
    .when(side >= space::HUGE, |button| {
        button.child(
            TextRole::BadgeStrong
                .apply(div())
                .absolute()
                .right_0()
                .top_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .size(px(space::XL))
                .bg(p.panel)
                .text_color(if selected { p.accent } else { p.text_secondary })
                .border_1()
                .border_color(p.hairline)
                .child((index + 1).to_string()),
        )
    })
}

pub(super) fn layer(
    session: &Session,
    p: &Palette,
    window: &Window,
    cx: &Context<BrowserWindowView>,
) -> AnyElement {
    let g = Geometry::fit(session.anchor, logical_size(window.viewport_size()));
    let choices = commands(session.origin.web);
    let selected = session.selection.and_then(|index| choices.get(index));
    let body = div()
        .relative()
        .size_full()
        .child(
            div()
                .absolute()
                .inset(px(g.radius * (1. - ORBIT)))
                .rounded_full()
                .border_1()
                .border_color(p.hairline),
        )
        .child(center(p, g, selected))
        .child(
            PushButton::press_target(
                "wheel-sectors",
                t("Command wheel"),
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let choice = g.sector(logical_point(event.position));
                    view.wheel_finish(choice, window, cx);
                }),
            )
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Right, cx.listener(dismiss))
            .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                view.wheel_select(g.sector(logical_point(event.position)), cx);
            })),
        )
        .children(
            choices.into_iter().enumerate().map(|(index, item)| {
                button(p, g, index, item, session.selection == Some(index), cx)
            }),
        );
    let overlay = div()
        .absolute()
        .inset_0()
        .child(
            PushButton::press_target("wheel-outside", t("Close"), cx.listener(dismiss))
                .absolute()
                .inset_0()
                .on_mouse_down(MouseButton::Right, cx.listener(dismiss))
                .on_mouse_move(cx.listener(|view, _, _, cx| view.wheel_select(None, cx)))
                .occlude(),
        )
        .child(
            p.popover_panel("command-wheel", g.radius)
                .animated_panel(p.panel)
                .debug_selector(|| "command-wheel".into())
                .absolute()
                .top(px(g.center.1 - g.radius))
                .left(px(g.center.0 - g.radius))
                .size(px(g.radius * 2.))
                .occlude()
                .track_focus(&session.focus)
                .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                    view.wheel_finish(None, window, cx);
                }))
                .child(body),
        );
    gpui::deferred(overlay)
        .with_priority(POPOVER_PRIORITY)
        .into_any_element()
}
