use super::{Row, SettingsWindowView, patch, revealed_block, rows, set, text_value};
use crate::look::Palette;
use crate::msg::Emit;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    PushButton, Segmented, SegmentedSize, focus_ring, keyboard_focus, keyboard_only,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{radius, space, typography::TextRole};
use crate::scale::px;
use gpui::{
    AnyElement, App, ElementId, Image, ImageFormat, IntoElement, ObjectFit, ParentElement,
    RenderOnce, SharedString, Styled, Window, div, img, prelude::*,
};
use std::sync::{Arc, OnceLock};
use yukon_state::settings::SettingsPatch;
use yukon_theme::BrowserTheme;

const ART_RATIO: f32 = 502. / 303.;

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

fn artwork(theme: BrowserTheme, dark: bool) -> gpui::Div {
    div()
        .debug_selector(move || format!("preview:browserTheme:{}", theme.name()))
        .relative()
        .w_full()
        .aspect_ratio(ART_RATIO)
        .child(
            img(preview(theme, dark))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(radius::control()))
                .object_fit(ObjectFit::Contain),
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
            .gap(px(space::XL))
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
                            .gap(px(space::ML))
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
                                        div()
                                            .id("preview")
                                            .w_full()
                                            .p(px(space::XS))
                                            .child(artwork(theme, p.surface_dark))
                                            .map(|face| {
                                                PushButton::picture_frame(face, group, selected, &p)
                                            }),
                                    )
                                    .when(selected && focused, |this| {
                                        this.child(focus_ring(p.form_accent, radius::card(), false))
                                    }),
                            )
                            .child(
                                div()
                                    .pl(px(space::XS))
                                    .flex()
                                    .items_center()
                                    .gap(px(space::S))
                                    .child(if selected {
                                        icon(Icon::CheckCircleFill, space::XL, p.form_accent)
                                    } else {
                                        icon(Icon::Circle, space::XL, p.text_secondary)
                                    })
                                    .child(
                                        (if selected {
                                            TextRole::Title
                                        } else {
                                            TextRole::TitleEmphasis
                                        })
                                        .apply(div())
                                        .text_color(p.text)
                                        .child(theme.name()),
                                    ),
                            )
                    }),
            )
    }
}

pub(super) fn picker(view: &SettingsWindowView, row: &'static Row) -> AnyElement {
    revealed_block(
        view,
        row,
        div()
            .child(
                TextRole::Heading
                    .apply(div())
                    .mb(px(space::L))
                    .child(rows::shown_keys(row.title)),
            )
            .child(ThemePicker {
                p: view.look.p,
                selected: view.state.settings.browser_theme,
                emit: view.emit.clone(),
            }),
    )
}

pub(super) fn scheme(
    view: &SettingsWindowView,
    row: &'static Row,
    options: rows::Options,
) -> AnyElement {
    let current = text_value(&view.state.settings, "appearance");
    let selected = options
        .iter()
        .position(|(key, _)| *key == current)
        .unwrap_or(0);
    let emit = view.emit.clone();
    let picker = options
        .iter()
        .zip([Icon::HalfCircle, Icon::Sun, Icon::Moon])
        .fold(
            Segmented::new("choice:appearance", selected, &view.look.p)
                .label(row.title)
                .selector("card:appearance.theme")
                .size(SegmentedSize::Large),
            |control, ((_, label), glyph)| control.labeled_option(*label, glyph),
        )
        .on_select(move |index, window, cx| {
            if let Some((key, _)) = options.get(index) {
                emit.send(set("appearance", *key), window, cx);
            }
        });
    revealed_block(
        view,
        row,
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(space::M))
            .child(
                TextRole::TitleEmphasis
                    .apply(div())
                    .child(rows::shown_keys(row.title)),
            )
            .child(picker),
    )
}
