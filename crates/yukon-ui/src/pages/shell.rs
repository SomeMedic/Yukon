use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*,
};

use crate::look::Palette;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::text_input::{InputStyle, TextInput};
use crate::primitives::tokens::space;
use yukon_theme::layout::library;

use yukon_state::{TabId, WindowId};

crate::window::forget::window_state! {
    static LIBRARY_SEARCH: std::collections::HashMap<(WindowId,TabId),gpui::WeakEntity<TextInput>>;
}

pub(super) fn bind_search(
    window: &WindowId,
    tab: &TabId,
    search: &Entity<TextInput>,
    p: &Palette,
    cx: &mut App,
) {
    search.update(cx, |input, cx| {
        input.set_style(
            InputStyle {
                font_size: library::ACTION_TEXT,
                ..InputStyle::palette(p)
            },
            cx,
        )
    });
    LIBRARY_SEARCH.with_borrow_mut(|fields| {
        let key = (window.clone(), tab.clone());
        if fields
            .get(&key)
            .is_some_and(|entry| entry.entity_id() == search.entity_id())
        {
            return;
        }
        fields.retain(|_, field| field.upgrade().is_some());
        fields.insert(key, search.downgrade());
    });
}

fn bound_search(owner: &WindowId, tab: &TabId) -> Option<Entity<TextInput>> {
    LIBRARY_SEARCH.with_borrow(|fields| {
        fields
            .get(&(owner.clone(), tab.clone()))
            .and_then(|field| field.upgrade())
    })
}

pub(crate) fn focus_library_search(
    owner: &WindowId,
    tab: &TabId,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(field) = bound_search(owner, tab) else {
        return false;
    };
    field.update(cx, |input, cx| input.select_all_text(cx));
    crate::primitives::text_input::focus_input(&field, window, cx);
    true
}

#[cfg(test)]
pub(crate) fn library_search_focused(
    owner: &WindowId,
    tab: &TabId,
    window: &Window,
    cx: &App,
) -> bool {
    bound_search(owner, tab).is_some_and(|field| field.read(cx).is_focused(window))
}

pub const SEARCH_MAX_WIDTH: f32 = 480.0;
pub const SEARCH_MIN_WIDTH: f32 = 160.0;

pub fn search_field(
    key: impl Into<SharedString>,
    placeholder: &'static str,
    initial: &str,
    p: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    let style = InputStyle::palette(p);
    let initial = initial.to_owned();
    window.use_keyed_state(ElementId::Name(key.into()), cx, move |_, cx| {
        let mut input = TextInput::new(placeholder, cx);
        input.set_style(style, cx);
        if !initial.is_empty() {
            input.set_text(initial, false, cx);
        }
        input
    })
}

pub const PAGE_WIDTH: f32 = 880.0;
pub const PAGE_TOOLBAR_HEIGHT: f32 = 64.0;
pub const PAGE_TOOLBAR_PAD_X: f32 = yukon_theme::tokens::space::XXXL;
pub const PAGE_TOOLBAR_GAP: f32 = yukon_theme::tokens::space::XL;
pub const PAGE_SIDE_WIDTH: f32 = 200.0;
pub const PAGE_TITLE_NUDGE: f32 = -2.0;

pub(super) fn selection_actions(
    count: usize,
    cancel_id: &'static str,
    delete_id: &'static str,
    p: &Palette,
    cancel: impl Fn(&mut App) + 'static,
    delete: impl Fn(&mut App) + 'static,
) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(space::M))
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(crate::primitives::tokens::type_size::small()))
                .text_color(p.text_secondary)
                .child(crate::i18n::tf(
                    "Selected {count}",
                    &[("count", &count.to_string())],
                )),
        )
        .child(
            PushButton::new(cancel_id, "Cancel", p)
                .selector(cancel_id)
                .on_click(move |_, _, cx| cancel(cx)),
        )
        .child(
            PushButton::new(delete_id, "Delete", p)
                .selector(delete_id)
                .kind(ButtonKind::Destructive)
                .on_click(move |_, _, cx| delete(cx)),
        )
        .into_any_element()
}

pub fn page_header(
    title: &'static str,
    search: Option<gpui::Div>,
    actions: Option<AnyElement>,
    p: &Palette,
    themed: bool,
) -> AnyElement {
    if themed {
        return library_header(title, search, actions, None, p);
    }
    div()
        .flex_none()
        .min_h(px(PAGE_TOOLBAR_HEIGHT))
        .py(px(space::M))
        .flex_wrap()
        .content_center()
        .px(px(PAGE_TOOLBAR_PAD_X))
        .flex()
        .items_center()
        .gap(px(PAGE_TOOLBAR_GAP))
        .child(
            TextRole::Display
                .apply(div())
                .flex_auto()
                .max_w(px(PAGE_SIDE_WIDTH))
                .whitespace_nowrap()
                .relative()
                .top(px(PAGE_TITLE_NUDGE))
                .text_color(p.text)
                .child(crate::i18n::t(title)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(SEARCH_MIN_WIDTH))
                .flex()
                .justify_center()
                .when_some(search, |this, search| {
                    this.child(
                        search
                            .debug_selector(|| "page-search".into())
                            .w_full()
                            .max_w(px(SEARCH_MAX_WIDTH)),
                    )
                }),
        )
        .child(
            div()
                .ml_auto()
                .min_w(px(PAGE_SIDE_WIDTH))
                .flex_none()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(space::M))
                .children(actions),
        )
        .into_any_element()
}

pub(super) fn board() -> gpui::Div {
    div().w_full().max_w(px(library::MAX_WIDTH)).min_w_0()
}

pub(super) fn board_frame() -> gpui::Div {
    div()
        .w_full()
        .px(gpui::relative(library::BOARD_INSET))
        .flex()
        .justify_center()
}

pub(crate) fn library_action(
    id: &'static str,
    label: &'static str,
    glyph: Option<Icon>,
    primary: bool,
    p: &Palette,
    handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let ink = if primary { p.on_accent } else { p.text };
    let title = crate::i18n::t(label);
    PushButton::surface(id, title, handler)
        .debug_selector(move || id.into())
        .h(px(library::SEARCH_HEIGHT))
        .rounded(px(library::chip_radius(p.browser_theme)))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(space::M))
        .px(px(library::ACTION_PAD))
        .bg(if primary { p.accent } else { p.panel })
        .when(!primary, |button| button.border_1().border_color(p.divider))
        .text_color(ink)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_size(px(library::ACTION_TEXT))
        .cursor_pointer()
        .whitespace_nowrap()
        .hover(|style| style.opacity(0.88))
        .active(|style| style.opacity(0.72))
        .when_some(glyph, |button, glyph| {
            button.child(icon(glyph, library::ACTION_ICON, ink))
        })
        .child(title)
        .into_any_element()
}

pub(super) fn library_header(
    title: &'static str,
    search: Option<gpui::Div>,
    actions: Option<AnyElement>,
    utility: Option<AnyElement>,
    p: &Palette,
) -> AnyElement {
    use crate::primitives::a11y::{Accessible, Role};
    use crate::primitives::tracked_text::tracked_text;
    use gpui::FontWeight;
    use yukon_theme::BrowserTheme::*;
    use yukon_theme::layout::appearance;
    let [offset, size, radius] = library::heading(p.browser_theme);
    let title_height = if p.browser_theme == Canoe { 48. } else { 43. };
    let weight = if p.browser_theme == Carbon {
        FontWeight::MEDIUM
    } else {
        FontWeight::BOLD
    };
    div()
        .flex_none()
        .w_full()
        .px(gpui::relative(library::BOARD_INSET))
        .pt(px(offset))
        .pb(px(library::CONTENT_GAP))
        .flex()
        .justify_center()
        .child(
            board()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(library::HEADING_GAP))
                .child(
                    div()
                        .flex_auto()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(library::CHIP_SPACE))
                        .child(
                            div()
                                .id(title)
                                .a11y(Role::Heading, title)
                                .when(p.browser_theme == Canoe, |label| {
                                    label.font_family("Georgia")
                                })
                                .child(
                                    tracked_text(
                                        crate::i18n::t(title),
                                        size,
                                        title_height,
                                        appearance::tracking(p.browser_theme, size),
                                    )
                                    .weight(weight)
                                    .color(p.text),
                                ),
                        )
                        .children(utility),
                )
                .when_some(search, |row, field| {
                    row.child(
                        field
                            .debug_selector(|| "page-search".into())
                            .w(px(library::SEARCH_WIDTH))
                            .max_w_full()
                            .h(px(library::SEARCH_HEIGHT))
                            .px(px(library::CHIP_SPACE))
                            .gap(px(library::SEARCH_GAP))
                            .rounded(px(radius))
                            .border_color(p.divider)
                            .bg(p.panel)
                            .child(
                                crate::primitives::controls::KeyCap::hint("⌘ F", p)
                                    .w(px(library::SEARCH_HINT_WIDTH))
                                    .h(px(library::SEARCH_HINT_HEIGHT))
                                    .rounded(px(library::SEARCH_HINT_RADIUS))
                                    .text_size(px(library::DETAIL))
                                    .bg(p.text.opacity(library::SEARCH_HINT_OPACITY))
                                    .flex_none(),
                            ),
                    )
                })
                .children(actions),
        )
        .into_any_element()
}

pub fn page_frame_with(
    id: &'static str,
    header: AnyElement,
    body: AnyElement,
    overlay: Option<AnyElement>,
) -> AnyElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(header)
        .child(div().flex_1().min_h_0().relative().child(body))
        .children(overlay)
        .into_any_element()
}
