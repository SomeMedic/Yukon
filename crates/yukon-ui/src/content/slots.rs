use super::split_view::{Divider, DividerKind, HANDLE_LENGTH, HANDLE_THICKNESS};
use super::web_slot::page_hole_cover;
use crate::chrome_slots::{self, SlotId};
use crate::primitives::hover_fill::{bounds_probe, press_state, resolve_interaction, track_press};
use crate::primitives::theme_bridge::{hsla, theme_color};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::page_overlays::{HudShape, STATUS_HEIGHT, hud_plate, status_display, window_colors};
use gpui::{
    AnyElement, App, ElementId, Hsla, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*,
};
use yukon_state::{SplitId, TabId};
use yukon_theme::tokens::space;

#[derive(IntoElement)]
struct Grip {
    key: usize,
    vertical: bool,
    ink: Hsla,
    accent: Hsla,
}

impl RenderOnce for Grip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::from(("split-handle-mark", self.key));
        let state = press_state(&id, window, cx);
        let shown = resolve_interaction(
            &state,
            None,
            |over, down| over || down,
            !window.is_visible(),
            window,
            cx,
        );
        let dot = if shown.fill <= 0. {
            self.ink
        } else {
            hsla(theme_color(self.ink).mix(theme_color(self.accent), shown.fill))
        };
        let spacing = 3.;
        track_press(div().id(id), &state)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(bounds_probe(&state))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(spacing))
                    .when(self.vertical, |line| line.flex_col())
                    .children((0..3).map(|_| div().size(px(spacing)).rounded_full().bg(dot))),
            )
    }
}

pub(super) fn divider_mark(
    c: &Chrome,
    split: &SplitId,
    divider: Divider,
    key: usize,
    group: SharedString,
    mark: Hsla,
) -> AnyElement {
    let stock = || {
        if c.layout.browser_theme.is_some() {
            return Grip {
                key,
                vertical: divider.vertical,
                ink: c.p.text_secondary,
                accent: c.p.accent,
            }
            .into_any_element();
        }
        let (w, h) = if divider.vertical {
            (HANDLE_THICKNESS, HANDLE_LENGTH)
        } else {
            (HANDLE_LENGTH, HANDLE_THICKNESS)
        };
        div()
            .id(("split-handle-mark", key))
            .w(px(w))
            .h(px(h))
            .rounded_full()
            .bg(mark)
            .opacity(0.0)
            .group_hover(group.clone(), |style| {
                style.opacity(crate::primitives::tokens::opacity::TINT_HOVER)
            })
            .group_active(group, |style| {
                style.opacity(crate::primitives::tokens::opacity::MUTED)
            })
            .into_any_element()
    };
    let slot = SlotId::ContentSplitDivider;
    let window = c.window.id.as_str();
    let inspect = chrome_slots::inspection::inspecting(slot);
    if !inspect && !chrome_slots::active(slot) {
        return stock();
    }
    let id = match divider.kind {
        DividerKind::Root(i) => format!("{split}:{i}"),
        DividerKind::Stack => format!("{split}:stack"),
    };
    if !inspect && !chrome_slots::shown_for(slot, window, Some(&id)) {
        return stock();
    }
    chrome_slots::compose(SlotId::ContentSplitDivider, window, Some(&id), || {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(stock())
            .into_any_element()
    })
}

pub(crate) fn status(c: &Chrome, tab: &TabId, text: &str) -> AnyElement {
    chrome_slots::compose_covered(
        SlotId::ContentStatusBar,
        c.window.id.as_str(),
        Some(tab.as_str()),
        || {
            hud_plate(HudShape::Tile, STATUS_HEIGHT, c.look.dark)
                .child(
                    div()
                        .h(px(STATUS_HEIGHT))
                        .px(px(space::M))
                        .flex()
                        .items_center()
                        .text_size(px(crate::primitives::tokens::type_size::small()))
                        .text_color(window_colors(c.look.dark).status_text)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        .child(SharedString::from(status_display(text))),
                )
                .into_any_element()
        },
        Some(&page_hole_cover),
    )
}

pub(crate) fn pane(c: &Chrome, tab: &TabId, stock: AnyElement) -> AnyElement {
    let window = c.window.id.as_str();
    let key = Some(tab.as_str());
    let body = chrome_slots::compose_covered(
        SlotId::ContentRoot,
        window,
        key,
        || stock,
        Some(&|element| page_hole_cover(div().size_full().child(element).into_any_element())),
    );
    let bar = || div().absolute().left_0().right_0();
    let empty = || div().into_any_element();
    let top = chrome_slots::shown_for(SlotId::ContentTopBar, window, key).then(|| {
        bar().top_0().child(chrome_slots::compose_covered(
            SlotId::ContentTopBar,
            window,
            key,
            empty,
            Some(&page_hole_cover),
        ))
    });
    let bottom = chrome_slots::shown_for(SlotId::ContentBottomBar, window, key).then(|| {
        bar().bottom_0().child(chrome_slots::compose_covered(
            SlotId::ContentBottomBar,
            window,
            key,
            empty,
            Some(&page_hole_cover),
        ))
    });
    if top.is_none() && bottom.is_none() {
        return body;
    }
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .child(body)
        .children(top)
        .children(bottom)
        .into_any_element()
}
