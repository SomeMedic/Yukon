mod board;

use super::{Row, SettingsWindowView, patch, revealed_block, rows, set, text_value};
use crate::i18n::t;
use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    ButtonKind, PushButton, Segmented, SegmentedSize, focus_ring, keyboard_focus, keyboard_only,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::space;
use crate::scale::px;
pub(crate) use board::page;
use gpui::FontWeight;
use gpui::{
    AnyElement, App, ElementId, Image, ImageFormat, IntoElement, ObjectFit, ParentElement,
    RenderOnce, SharedString, Styled, Window, div, img, prelude::*,
};
use std::sync::{Arc, OnceLock};
use yukon_state::settings::SettingsPatch;
use yukon_theme::BrowserTheme;
use yukon_theme::layout::appearance as a;

fn preview(theme: BrowserTheme, dark: bool) -> Arc<Image> {
    macro_rules! art {
        ($name:literal) => {{
            static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
            IMAGE
                .get_or_init(|| {
                    let bytes = include_bytes!(concat!("../previews/", $name, ".png"));
                    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
                })
                .clone()
        }};
    }
    match (theme, dark) {
        (BrowserTheme::Lagoon, false) => art!("lagoon-light"),
        (BrowserTheme::Lagoon, true) => art!("lagoon-dark"),
        (BrowserTheme::Carbon, false) => art!("carbon-light"),
        (BrowserTheme::Carbon, true) => art!("carbon-dark"),
        (BrowserTheme::Canoe, false) => art!("canoe-light"),
        (BrowserTheme::Canoe, true) => art!("canoe-dark"),
    }
}

fn artwork(theme: BrowserTheme, p: &Palette) -> gpui::Div {
    div()
        .debug_selector(move || format!("preview:browserTheme:{}", theme.name()))
        .relative()
        .w_full()
        .aspect_ratio(a::PREVIEW_RATIO)
        .child(
            img(preview(theme, p.surface_dark))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(a::tile(p.browser_theme)))
                .object_fit(ObjectFit::Fill),
        )
}

#[derive(IntoElement)]
struct ThemePicker {
    p: Palette,
    selected: BrowserTheme,
    emit: Emit,
}

impl RenderOnce for ThemePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::from("cards:appearance.browserTheme");
        let focus = keyboard_focus(&id, true, window, cx);
        let p = self.p;
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id(id)
            .a11y(Role::RadioGroup, "Browser theme")
            .flex()
            .gap(px(a::PREVIEW_GAP))
            .children(
                BrowserTheme::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, theme)| {
                        let selected = theme == self.selected;
                        let id = SharedString::from(format!(
                            "card:appearance.browserTheme:{}",
                            theme.name().to_ascii_lowercase()
                        ));
                        let group = id.clone();
                        let emit = self.emit.clone();
                        let command = |theme: BrowserTheme| {
                            patch(SettingsPatch::new().set("browserTheme", theme))
                        };
                        PushButton::choice(id.clone(), theme.name(), selected)
                            .debug_selector(move || id.to_string())
                            .group(group.clone())
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(a::PREVIEW_LABEL_GAP))
                            .when(selected, |button| {
                                keyboard_only(button, &focus).on_key_down(
                                    move |event, window, cx| {
                                        let themes = BrowserTheme::ALL;
                                        if let Some(next) = Segmented::selection_for_key(
                                            &event.keystroke,
                                            index,
                                            themes.len(),
                                        ) {
                                            cx.stop_propagation();
                                            window.prevent_default();
                                            if next != index {
                                                emit.send(command(themes[next]), window, cx);
                                            }
                                        }
                                    },
                                )
                            })
                            .on_click(self.emit.click(command(theme)))
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .child(
                                        div().id("preview").w_full().child(artwork(theme, &p)).map(
                                            |face| {
                                                PushButton::browser_picture(
                                                    face, group, selected, &p,
                                                )
                                            },
                                        ),
                                    )
                                    .when(selected && focused, |this| {
                                        this.child(focus_ring(
                                            p.form_accent,
                                            a::tile(p.browser_theme) + a::PREVIEW_INSET,
                                            false,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .pl(px(space::XS))
                                    .flex()
                                    .items_center()
                                    .gap(px(a::CHECK_GAP))
                                    .child(
                                        div()
                                            .flex_none()
                                            .flex()
                                            .justify_center()
                                            .w(px(a::CHECK_WIDTH))
                                            .child(if selected {
                                                icon(
                                                    Icon::CheckCircleFill,
                                                    a::SECTION_TITLE,
                                                    p.form_accent,
                                                )
                                            } else {
                                                icon(
                                                    Icon::Circle,
                                                    a::SECTION_TITLE,
                                                    p.text_secondary,
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(a::LABEL))
                                            .line_height(px(a::PREVIEW_LABEL_HEIGHT))
                                            .font_weight(if selected {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(p.text)
                                            .child(theme.name()),
                                    ),
                            )
                    }),
            )
    }
}

fn section_title(label: &'static str) -> gpui::Div {
    div()
        .text_size(px(a::SECTION_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(a::SECTION_HEIGHT))
        .child(t(label))
}

pub(super) fn picker(view: &SettingsWindowView, row: &'static Row) -> AnyElement {
    revealed_block(
        view,
        row,
        div()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb(px(a::PREVIEW_TITLE_GAP))
                    .child(section_title(row.title))
                    .child(
                        PushButton::new("open-appearance-page", "Open in New Tab", &view.look.p)
                            .selector("open-appearance-page")
                            .kind(ButtonKind::Link)
                            .on_click(view.emit.click(Msg::OpenSettingsUrl {
                                url: crate::pages::InternalPage::Appearance.url(),
                                profile: None,
                            })),
                    ),
            )
            .child(ThemePicker {
                p: view.look.p,
                selected: view.state.settings.browser_theme,
                emit: view.emit.clone(),
            })
            .child(crate::wallpaper::Picker(view.look.p)),
    )
}

pub(super) fn scheme(
    view: &SettingsWindowView,
    row: &'static Row,
    options: rows::Options,
) -> AnyElement {
    revealed_block(
        view,
        row,
        scheme_row(&view.look.p, &view.state.settings, &view.emit, options),
    )
}

pub(crate) fn setup_appearance(
    p: &Palette,
    settings: &yukon_state::settings::Settings,
    emit: &Emit,
) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(ThemePicker {
            p: *p,
            selected: settings.browser_theme,
            emit: emit.clone(),
        })
        .child(scheme_row(p, settings, emit, rows::MODES))
}

fn scheme_row(
    p: &Palette,
    settings: &yukon_state::settings::Settings,
    emit: &Emit,
    options: rows::Options,
) -> gpui::Div {
    let current = text_value(settings, "appearance");
    let selected = options
        .iter()
        .position(|(key, _)| *key == current)
        .unwrap_or(0);
    let emit = emit.clone();
    let picker = options
        .iter()
        .zip([Icon::HalfCircle, Icon::Sun, Icon::Moon])
        .fold(
            Segmented::new("choice:appearance", selected, p)
                .label(t("Color scheme"))
                .selector("card:appearance.theme")
                .size(SegmentedSize::Appearance(p.browser_theme))
                .wrap(true),
            |control, ((_, label), glyph)| control.labeled_option(*label, glyph),
        )
        .on_select(move |index, window, cx| {
            if let Some((key, _)) = options.get(index) {
                emit.send(set("appearance", *key), window, cx);
            }
        });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(space::M))
        .child(
            div()
                .text_size(px(a::LABEL))
                .font_weight(FontWeight::MEDIUM)
                .child(t("Color scheme")),
        )
        .child(picker)
}
