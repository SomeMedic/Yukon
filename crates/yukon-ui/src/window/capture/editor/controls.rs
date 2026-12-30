use gpui::{AnyElement, Context, Hsla, div, prelude::*};
use yukon_theme::tokens::{icon_button, radius, space};

use super::Editor;
use super::paint::{Backdrop, Brush};
use crate::i18n::t;
use crate::look::Palette;
use crate::primitives::controls::{
    ButtonKind, IconButton, PushButton, Segmented, color_swatch, tooltip,
};
use crate::primitives::icons::Icon;
use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use crate::window::browser_window::BrowserWindowView;
use crate::window::capture::CaptureMsg;

const BRUSHES: [Brush; 4] = [Brush::Arrow, Brush::Pen, Brush::Box, Brush::Blur];
const NARROW: f32 = 490.;
const WIDE: f32 = 860.;
pub(super) const ROW: f32 = icon_button::TOOLBAR.box_size + 2. * space::M;

pub(super) fn height(width: f32) -> f32 {
    if width < NARROW {
        ROW + icon_button::TOOLBAR.box_size + space::S
    } else {
        ROW
    }
}

fn inks(p: &Palette) -> [(Hsla, &'static str); 5] {
    [
        (p.destructive, t("Red ink")),
        (p.warning, t("Amber ink")),
        (p.success, t("Green ink")),
        (p.form_accent, t("Accent ink")),
        (p.text, t("Neutral ink")),
    ]
}

fn backdrops(p: &Palette) -> [Backdrop; 3] {
    [
        Backdrop {
            start: p.form_accent,
            end: p.success,
        },
        Backdrop {
            start: p.warning,
            end: p.destructive,
        },
        Backdrop {
            start: p.text_secondary,
            end: p.panel,
        },
    ]
}

impl Editor {
    pub(super) fn ink(&self, p: &Palette) -> Hsla {
        inks(p)[self.color].0
    }

    pub(super) fn header(
        &self,
        width: f32,
        p: &Palette,
        cx: &Context<BrowserWindowView>,
    ) -> AnyElement {
        let compact = width < NARROW;
        let mut bar = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(space::XS))
            .px(px(space::M))
            .child(
                IconButton::new("shot-cancel", Icon::XMark, p)
                    .selector("shot-cancel")
                    .label(t("Cancel"))
                    .tooltip(t("Cancel"), p)
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.capture(CaptureMsg::Cancel, window, cx)
                    })),
            );
        if width > 560. {
            bar = bar.child(
                TextRole::BodyStrong
                    .apply(div())
                    .ml(px(space::S))
                    .text_color(p.text)
                    .child(t("Smart screenshot")),
            );
        }
        if width > 650.
            && let Some(preview) = &self.preview
        {
            let size = preview.picture.size(0);
            bar = bar.child(
                TextRole::Caption
                    .apply(div())
                    .ml(px(space::S))
                    .text_color(p.text_secondary)
                    .child(format!("{} × {}", size.width.0, size.height.0)),
            );
        }
        bar = bar.child(div().flex_1());
        for (redo, id, label, icon, disabled) in [
            (
                false,
                "shot-undo",
                t("Undo"),
                Icon::Undo,
                self.history.past.is_empty(),
            ),
            (
                true,
                "shot-redo",
                t("Redo"),
                Icon::Reload,
                self.history.future.is_empty(),
            ),
        ] {
            bar = bar.child(
                IconButton::new(id, icon, p)
                    .selector(id)
                    .size(icon_button::L)
                    .label(label)
                    .tooltip(label, p)
                    .disabled(disabled)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(editor) = view.capture.editor.as_mut() {
                            editor.undo(redo, cx);
                        }
                    })),
            );
        }
        for (save, id, label, icon, kind) in [
            (
                true,
                "shot-save",
                t("Save PNG"),
                Icon::Download,
                ButtonKind::Plain,
            ),
            (
                false,
                "shot-copy",
                t("Copy"),
                Icon::Copy,
                ButtonKind::Primary,
            ),
        ] {
            let click = cx.listener(move |view, _, _, cx| view.shot_export(save, cx));
            if compact {
                bar = bar.child(
                    IconButton::new(id, icon, p)
                        .selector(id)
                        .label(label)
                        .tooltip(label, p)
                        .disabled(!self.ready())
                        .on_click(click),
                );
            } else {
                bar = bar.child(
                    PushButton::new(id, label, p)
                        .selector(id)
                        .kind(kind)
                        .icon(icon)
                        .disabled(!self.ready())
                        .loading(self.rendering && !save)
                        .on_click(click),
                );
            }
        }
        bar.into_any_element()
    }

    pub(super) fn tools(
        &self,
        width: f32,
        p: &Palette,
        cx: &Context<BrowserWindowView>,
    ) -> AnyElement {
        let mut brushes = Segmented::new("shot-brush", self.brush as usize, p)
            .selector("shot-brush")
            .label(t("Annotation tool"));
        for (name, glyph) in [
            (t("Arrow"), Icon::ArrowUpRight),
            (t("Pen"), Icon::Pencil),
            (t("Outline"), Icon::Square),
            (t("Blur"), Icon::EyeSlash),
        ] {
            brushes = if width >= WIDE {
                brushes.labeled_option(name, glyph)
            } else {
                brushes.option(name, Some(glyph))
            };
        }
        let brushes = brushes.on_select(cx.processor(|view, index, _, cx| {
            if let Some(editor) = view.capture.editor.as_mut() {
                editor.brush = BRUSHES[index];
                cx.notify();
            }
        }));
        let mut options = div().flex().items_center().gap(px(space::XXS));
        let mut swatches = div().flex().items_center().gap(px(space::XS));
        for (index, (color, label)) in inks(p).into_iter().enumerate() {
            let swatch = color_swatch(
                format!("shot-ink-{index}"),
                label,
                color,
                index == self.color,
            )
            .tooltip(tooltip(label.into(), p))
            .when(self.brush != Brush::Blur, |button| {
                button.on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = view.capture.editor.as_mut() {
                        editor.color = index;
                        cx.notify();
                    }
                }))
            });
            swatches = swatches.child(swatch);
        }
        options = options.child(swatches.when(self.brush == Brush::Blur, |row| {
            row.opacity(yukon_theme::tokens::DISABLED_OPACITY)
        }));
        let weight = [t("Thin line"), t("Medium line"), t("Thick line")][self.width];
        options = options.child(
            IconButton::new("shot-width", Icon::Sliders, p)
                .size(icon_button::L)
                .tooltip(weight, p)
                .label(weight)
                .disabled(self.brush == Brush::Blur)
                .on_click(cx.listener(|view, _, _, cx| {
                    if let Some(editor) = view.capture.editor.as_mut() {
                        editor.width = (editor.width + 1) % 3;
                        cx.notify();
                    }
                })),
        );
        let choices = backdrops(p);
        let background = self.history.background();
        let label = t("Cycle background");
        options = options.child(
            IconButton::new("shot-background", Icon::Photo, p)
                .selector("shot-background")
                .size(icon_button::L)
                .toggled(background.map(|_| p.row_selected))
                .label(label)
                .tooltip(label, p)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = view.capture.editor.as_mut() {
                        editor.background(&choices, cx);
                    }
                })),
        );
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(height(width)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .rounded(px(radius::card()))
                    .bg(p.group_fill)
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .px(px(space::M))
                    .py(px(space::XS))
                    .when(width < NARROW, |bar| bar.flex_col())
                    .child(brushes)
                    .child(options),
            )
            .into_any_element()
    }
}
