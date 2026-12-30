use gpui::{
    AnyElement, App, Context, CursorStyle, DispatchPhase, ImageSource, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, PathBuilder, Pixels, Point, Window,
    canvas, div, img, point, prelude::*,
};
use yukon_theme::tokens::space;

use super::paint::{Brush, Dot};
use super::{Editor, controls};
use crate::i18n::t;
use crate::keybindings::Dismiss;
use crate::primitives::tokens::typography::TextRole;
use crate::scale::px;
use crate::window::browser_window::BrowserWindowView;
use crate::window::capture::{CaptureMsg, overlay::pane_corners};
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::place_at::PlaceAt;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub image: Rect,
    pub content: Rect,
    pub scale: f32,
}

impl Layout {
    pub fn fit(pane: Rect, size: Dot, margin: f32) -> Self {
        let w = (pane.w - 2. * space::XL).max(1.);
        let h = (pane.h - controls::ROW - controls::height(pane.w) - 2. * space::M).max(1.);
        let scale = (w / size.0).min(h / size.1).min(3.);
        let image = Rect::new(
            (pane.w - scale * size.0) * 0.5,
            controls::ROW + space::M + (h - scale * size.1) * 0.5,
            size.0 * scale,
            size.1 * scale,
        );
        let inset = margin * scale;
        let content = Rect::new(
            image.x + inset,
            image.y + inset,
            image.w - 2. * inset,
            image.h - 2. * inset,
        );
        Self {
            image,
            content,
            scale,
        }
    }

    pub fn local(&self, x: f32, y: f32) -> Dot {
        let r = self.content;
        (
            (x - r.x).clamp(0., r.w) / self.scale,
            (y - r.y).clamp(0., r.h) / self.scale,
        )
    }

    fn pointer(self, pane: Rect, pos: Point<Pixels>) -> Dot {
        let scale = crate::scale::current();
        self.local(
            f32::from(pos.x) / scale - pane.x,
            f32::from(pos.y) / scale - pane.y,
        )
    }
}

impl Editor {
    pub(in crate::window::capture) fn present(
        &self,
        view: &BrowserWindowView,
        c: &Chrome,
        pane: Rect,
        cx: &Context<BrowserWindowView>,
    ) -> AnyElement {
        let mut layer = pane_corners(div().id("shot-editor").place_at(pane).bg(c.p.panel), c)
            .debug_selector(|| "shot-editor".into())
            .occlude()
            .overflow_hidden()
            .track_focus(view.capture.focus())
            .key_context("Capture")
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                view.capture(CaptureMsg::Cancel, window, cx)
            }))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| view.shot_key(event, cx)))
            .on_scroll(|_, _, cx| cx.stop_propagation());
        if let Some(preview) = &self.preview {
            let size = preview.picture.size(0);
            let layout = Layout::fit(
                pane,
                (size.width.0 as f32, size.height.0 as f32),
                preview.margin as f32,
            );
            let ink = self.ink(c.p);
            layer = layer
                .child(
                    img(ImageSource::Render(preview.picture.clone()))
                        .place_at(layout.image)
                        .object_fit(ObjectFit::Fill),
                )
                .child(
                    div()
                        .id("shot-canvas")
                        .debug_selector(|| "shot-canvas".into())
                        .place_at(layout.content)
                        .overflow_hidden()
                        .cursor(CursorStyle::Crosshair)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                if let Some(editor) = view.capture.editor.as_mut() {
                                    editor.start(layout.pointer(pane, event.position), ink);
                                    cx.notify();
                                }
                            }),
                        )
                        .child(self.tracker(pane, layout, cx)),
                );
        } else {
            let label = if self.failed {
                t("Could not prepare this image. Try a smaller area.")
            } else {
                t("Preparing screenshot…")
            };
            layer = layer.child(
                TextRole::Body
                    .apply(div().centred_overlay())
                    .text_color(c.p.text)
                    .child(label),
            );
        }
        layer
            .child(self.header(pane.w, c.p, cx))
            .child(self.tools(pane.w, c.p, cx))
            .into_any_element()
    }

    fn tracker(&self, pane: Rect, layout: Layout, cx: &Context<BrowserWindowView>) -> AnyElement {
        let draft = self.draft.clone();
        let moved = cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
            let Some(editor) = &mut view.capture.editor else {
                return;
            };
            let Some(stroke) = &mut editor.draft else {
                return;
            };
            if event.pressed_button == Some(MouseButton::Left) {
                stroke.extend(layout.pointer(pane, event.position));
            } else {
                editor.draft = None;
            }
            cx.notify();
        });
        let released = cx.listener(move |view, event: &MouseUpEvent, _, cx| {
            if event.button == MouseButton::Left
                && let Some(editor) = &mut view.capture.editor
            {
                editor.finish(layout.pointer(pane, event.position), cx);
            }
        });
        canvas(
            |_, _, _| {},
            move |bounds, _, window: &mut Window, _: &mut App| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        moved(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        released(event, window, cx);
                    }
                });
                let Some(stroke) = draft else { return };
                if !stroke.usable() {
                    return;
                };
                let coord = |(x, y): Dot| {
                    point(
                        bounds.left() + px(layout.scale * x),
                        bounds.top() + px(layout.scale * y),
                    )
                };
                let path = stroke.path();
                let trace = |mut builder: PathBuilder| {
                    builder.move_to(coord(path[0]));
                    for dot in path.iter().skip(1) {
                        builder.line_to(coord(*dot));
                    }
                    builder.build()
                };
                if stroke.brush == Brush::Blur
                    && let Ok(area) = trace(PathBuilder::fill())
                {
                    window.paint_path(
                        area,
                        stroke
                            .ink
                            .opacity(crate::primitives::tokens::opacity::MARKER),
                    );
                }
                if let Ok(line) = trace(PathBuilder::stroke(px(
                    (stroke.width * layout.scale).max(1.)
                ))) {
                    window.paint_path(line, stroke.ink);
                }
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }
}
