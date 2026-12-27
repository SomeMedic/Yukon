use super::*;
use yukon_theme::layout::library;

impl PushButton {
    pub(crate) fn library_action(
        id: &'static str,
        title: &'static str,
        glyph: Option<Icon>,
        primary: bool,
        p: &Palette,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let ink = if primary { p.on_accent } else { p.text };
        Self::surface(id, title, handler)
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
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(library::ACTION_TEXT))
            .cursor_pointer()
            .whitespace_nowrap()
            .hover(|style| style.opacity(library::ACTION_HOVER_OPACITY))
            .active(|style| style.opacity(library::ACTION_PRESS_OPACITY))
            .when_some(glyph, |button, glyph| {
                button.child(icon(glyph, library::ACTION_ICON, ink))
            })
            .child(title)
    }

    pub(crate) fn library_chip_ink(active: bool, p: &Palette) -> Hsla {
        if active { p.accent } else { p.text_secondary }
    }

    pub(crate) fn library_chip(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        p: &Palette,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        Self::surface(id, label, handler)
            .flex_none()
            .relative()
            .h(px(library::CHIP_HEIGHT))
            .flex()
            .items_center()
            .gap(px(library::CHIP_GAP))
            .px(px(library::CHIP_PADDING))
            .rounded(px(library::chip_radius(p.browser_theme)))
            .when(active, |button| button.bg(p.row_selected))
            .text_size(px(library::ACTION_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Self::library_chip_ink(active, p))
            .cursor_pointer()
            .hover(|style| style.opacity(library::CHIP_HOVER_OPACITY))
    }
}
