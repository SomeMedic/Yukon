use super::controls::CommandOptionLook;
use super::favicon::{favicon_of, render_favicon, resolve_page_favicon};
use super::icons::{Icon, icon};
use super::list::ListRow;
use super::theme_bridge::hsla;
use super::tokens::{line_height, radius, space, type_size};
use crate::host::UiHost;
use crate::look::{Look, Palette};
use crate::scale::px;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Hsla, SharedString, Stateful, Window, div,
    prelude::*,
};
use yukon_state::{ProfileId, WindowId, omnibox::suggest::Suggestion};

pub const ROW_HEIGHT: f32 = 36.0;
pub const ROW_GAP_Y: f32 = space::XXS;
pub const ROW_PITCH: f32 = ROW_HEIGHT + 2.0 * ROW_GAP_Y;
pub const ROW_PAD_X: f32 = 13.0;
pub const ROW_GAP: f32 = 11.0;
pub const ROW_ICON: f32 = 13.0;
pub const ROW_CALC_ICON: f32 = 14.0;
pub const ROW_ICON_BOX: f32 = 16.0;

fn style(look: &Look) -> CommandOptionLook {
    CommandOptionLook {
        fill: hsla(look.theme.command_bar_selected()),
        hover: look.p.command_hover,
        inset: ROW_PAD_X,
        gap: ROW_GAP,
    }
}

pub fn row_slot(row: AnyElement) -> Div {
    div().flex_none().h(px(ROW_PITCH)).child(row)
}

pub fn option(
    id: impl Into<ElementId>,
    label: SharedString,
    selected: bool,
    look: &Look,
) -> Stateful<Div> {
    ListRow::command_option_with(id, label, selected, style(look))
        .h(px(ROW_HEIGHT))
        .my(px(ROW_GAP_Y))
}

pub fn button(
    id: SharedString,
    label: String,
    selected: bool,
    look: &Look,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let style = style(look);
    ListRow::surface(id, label, radius::control(), click)
        .h(px(ROW_HEIGHT))
        .px(px(style.inset))
        .gap(px(style.gap))
        .cursor_pointer()
        .when(selected, |row| row.bg(style.fill))
        .active(move |row| row.bg(style.fill))
}

pub fn spoken(title: &str, detail: Option<&str>) -> String {
    match detail {
        Some(detail) => format!("{title} — {detail}"),
        None => title.to_owned(),
    }
}

pub fn title(
    p: &Palette,
    title: String,
    accessory: Option<String>,
    title_limit: Option<f32>,
) -> Div {
    div()
        .flex_shrink(1.)
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_size(px(type_size::title()))
        .line_height(px(line_height::title()))
        .child(
            div()
                .flex_shrink(0.)
                .max_w_full()
                .when_some(title_limit, |this, width| this.max_w(px(width)))
                .truncate()
                .text_color(p.text)
                .child(SharedString::from(title)),
        )
        .when_some(accessory, |this, accessory| {
            this.child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .text_color(p.text_secondary)
                    .child(SharedString::from(format!(" — {accessory}"))),
            )
        })
}

pub(crate) fn glyph_box(name: Icon, size: f32, tint: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(ROW_ICON_BOX))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(name, size, tint))
}

pub fn leading(
    host: &dyn UiHost,
    window: &WindowId,
    profile: &ProfileId,
    p: &Palette,
    s: &Suggestion,
    tint: Hsla,
) -> AnyElement {
    match s {
        Suggestion::Page {
            url,
            title,
            favicon,
            ..
        }
        | Suggestion::Provider {
            url,
            title,
            icon: favicon,
            ..
        } => {
            let shown = favicon_of(url, favicon.as_deref(), None, title);
            render_favicon(
                &resolve_page_favicon(shown, url, host, profile),
                ROW_ICON_BOX,
                p,
            )
        }
        Suggestion::Search { .. } => glyph_box(Icon::Search, ROW_ICON, tint).into_any_element(),
        Suggestion::Calc { .. } => {
            glyph_box(Icon::EqualCircle, ROW_CALC_ICON, tint).into_any_element()
        }
        Suggestion::Action { icon: name, .. } => div()
            .flex_none()
            .size(px(ROW_ICON_BOX))
            .flex()
            .items_center()
            .justify_center()
            .child(crate::primitives::icons::symbol_icon(
                SharedString::from(
                    name.clone()
                        .unwrap_or_else(|| Icon::Command.symbol_name().to_owned()),
                ),
                Icon::Command,
                ROW_ICON,
                tint,
            ))
            .into_any_element(),
        Suggestion::Extension { id, .. } => {
            let list = host.extensions(window);
            match list.find(id).and_then(|x| x.icon.clone()) {
                Some(image) => gpui::img(image)
                    .flex_none()
                    .size(px(ROW_ICON_BOX))
                    .into_any_element(),
                None => glyph_box(Icon::PuzzleExtension, ROW_ICON, tint).into_any_element(),
            }
        }
    }
}

pub fn hint(p: &Palette, label: String, has_tab: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .flex_shrink(1.0)
        .min_w_0()
        .max_w(px(180.))
        .text_size(px(type_size::small()))
        .text_color(p.text_tertiary)
        .child(
            crate::primitives::fade_label::fade_label(label, p.text_tertiary, type_size::small())
                .hug(),
        )
        .when(has_tab, |this| {
            this.child(
                div()
                    .flex_none()
                    .child(SharedString::new_static("\u{21e5}")),
            )
        })
}

pub(crate) fn browser_option(
    id: impl Into<ElementId>,
    label: SharedString,
    selected: bool,
    look: &Look,
) -> Stateful<Div> {
    use super::a11y::{Accessible, Role};
    use yukon_theme::layout::search::{ICON_GAP, ROW_PAD, SearchLayout};
    let theme = look.p.browser_theme;
    let metrics = SearchLayout::of(theme);
    let fill = if look.p.browser_surface_fill.is_none() {
        hsla(look.theme.command_bar_selected())
    } else if theme == yukon_theme::BrowserTheme::Lagoon && !look.high_contrast {
        hsla(theme.colors(false).accent)
    } else {
        look.p.row_selected
    };
    div()
        .id(id)
        .a11y_raw(Role::ListBoxOption, label)
        .aria_selected(selected)
        .relative()
        .flex()
        .items_center()
        .when(selected, |row| row.bg(fill))
        .rounded(px(metrics.row_radius))
        .px(px(ROW_PAD))
        .gap(px(ICON_GAP))
        .cursor_pointer()
        .h(px(metrics.row))
}

pub(crate) fn browser_title(p: &Palette, title: String, detail: Option<String>) -> Div {
    div()
        .flex_shrink(1.)
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(px(yukon_theme::layout::search::ICON_GAP))
        .line_height(px(line_height::title()))
        .whitespace_nowrap()
        .child(
            div()
                .flex_shrink(0.)
                .max_w_full()
                .truncate()
                .text_size(px(type_size::title()))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(p.text)
                .child(SharedString::from(title)),
        )
        .when_some(detail, |this, detail| {
            this.child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .text_size(px(type_size::body()))
                    .text_color(p.text_secondary)
                    .child(SharedString::from(detail)),
            )
        })
}

pub(crate) fn browser_icon(
    host: &dyn UiHost,
    window: &WindowId,
    profile: &ProfileId,
    look: &Look,
    p: &Palette,
    s: &Suggestion,
) -> Div {
    use yukon_theme::layout::search::{ICON_BOX, RESULT_FAVICON};
    let mark = match s {
        Suggestion::Search { .. } => {
            icon(Icon::Search, type_size::large(), p.text).into_any_element()
        }
        Suggestion::Page {
            tab_id: None,
            bookmarked: true,
            ..
        } => icon(Icon::Bookmark, type_size::large(), p.text_secondary).into_any_element(),
        Suggestion::Page {
            tab_id: None,
            visited: true,
            ..
        } => icon(Icon::Clock, type_size::large(), p.text_secondary).into_any_element(),
        Suggestion::Page {
            url,
            title,
            favicon,
            ..
        } => {
            use crate::sidebar::row_look;

            let shown = favicon_of(url, favicon.as_deref(), None, title);
            let face = resolve_page_favicon(shown, url, host, profile);
            div()
                .relative()
                .size(px(RESULT_FAVICON))
                .when(p.dark, |wrap| {
                    let surfaces = row_look::surfaces_under(look, &[p.panel]);
                    let lift = row_look::favicon_lift_on(look, &face, surfaces);
                    wrap.children(row_look::favicon_chip(&lift, RESULT_FAVICON))
                })
                .child(render_favicon(&face, RESULT_FAVICON, p))
                .into_any_element()
        }
        _ => leading(host, window, profile, p, s, p.text_secondary),
    };
    div()
        .flex_none()
        .size(px(ICON_BOX))
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}
