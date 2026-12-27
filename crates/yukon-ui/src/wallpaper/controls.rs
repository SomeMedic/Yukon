use super::{Kind, Library, Problem, Scene, Slot, choose, movie, restore};
use crate::i18n::{t, tf};
use crate::look::Palette;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::tokens::{radius, space, type_size};
use crate::scale::px;
use gpui::{App, FontWeight, IntoElement, RenderOnce, Window, div, prelude::*};
use yukon_theme::layout::appearance as a;

impl Problem {
    fn message(self) -> &'static str {
        match self {
            Self::Read => t("Couldn’t read the file."),
            Self::Size => t("The file exceeds 20 MB."),
            Self::Format if movie::SUPPORTED => t("Choose a GIF or MP4 file."),
            Self::Format => t("Choose a GIF file."),
            Self::Decode => t("This background can’t be played."),
            Self::Save => t("Couldn’t save the background."),
        }
    }
}

#[derive(IntoElement)]
pub(crate) struct Picker(pub(crate) Palette);

fn detail(slot: Slot, p: &Palette) -> String {
    if slot.busy {
        return t("Checking file…").into();
    }
    let mode = if p.dark { t("Dark") } else { t("Light") };
    let theme = p.browser_theme.name();
    if let Some(kind) = slot.custom {
        let format = match kind {
            Kind::Gif => "GIF",
            Kind::Mp4 => "MP4",
        };
        tf(
            "{theme} · {mode} · {format}",
            &[("theme", theme), ("mode", mode), ("format", format)],
        )
    } else if movie::SUPPORTED {
        tf(
            "{theme} · {mode} · GIF or MP4 up to 20 MB",
            &[("theme", theme), ("mode", mode)],
        )
    } else {
        tf(
            "{theme} · {mode} · GIF up to 20 MB",
            &[("theme", theme), ("mode", mode)],
        )
    }
}

impl RenderOnce for Picker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.0;
        let scene = Scene::new(p.browser_theme, p.dark);
        let Some(library) = cx.try_global::<Library>() else {
            return gpui::Empty.into_any_element();
        };
        let slot = library.slots[scene.0];
        let custom = slot.custom.is_some();
        let label = if custom {
            t("Replace…")
        } else {
            t("Choose file…")
        };
        div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .mt(px(a::PREVIEW_GAP))
            .gap(px(space::XS))
            .debug_selector(|| "wallpaper-setting".into())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(space::M))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(a::ROW_GAP))
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(a::ROW_HEIGHT))
                                    .h(px(a::SEGMENT_HEIGHT))
                                    .child(super::Poster {
                                        theme: p.browser_theme,
                                        dark: p.dark,
                                        radius: radius::control(),
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(space::XS))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(a::LABEL))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(t("New tab background")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(type_size::small()))
                                            .text_color(p.text_secondary)
                                            .child(detail(slot, &p)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(a::ROW_GAP))
                            .items_center()
                            .when(custom, |bar| {
                                bar.child(
                                    PushButton::new("wallpaper-reset", t("Restore default"), &p)
                                        .selector("wallpaper-reset")
                                        .kind(ButtonKind::Link)
                                        .disabled(slot.busy)
                                        .on_click(move |_, _, cx| restore(cx, scene)),
                                )
                            })
                            .child(
                                PushButton::new("wallpaper-choose", label, &p)
                                    .selector("wallpaper-choose")
                                    .loading(slot.busy)
                                    .when(movie::SUPPORTED, |button| {
                                        button.tooltip(t("Video plays without sound."))
                                    })
                                    .on_click(move |_, _, cx| choose(cx, scene)),
                            ),
                    ),
            )
            .when_some(slot.error, |column, error| {
                column.child(
                    div()
                        .debug_selector(|| "wallpaper-error".into())
                        .text_size(px(type_size::small()))
                        .text_color(p.destructive)
                        .child(error.message()),
                )
            })
            .into_any_element()
    }
}
