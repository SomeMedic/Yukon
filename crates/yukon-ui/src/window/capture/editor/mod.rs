mod controls;
mod paint;
mod surface;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use futures::channel::oneshot;
use gpui::{Context, Hsla, KeyDownEvent, RenderImage, Task, Window};
use image::RgbaImage;

use super::CaptureEdit;
use crate::window::browser_window::BrowserWindowView;
use paint::{Backdrop, Brush, Change, Dot, History, Stroke};

struct Preview {
    picture: Arc<RenderImage>,
    margin: u32,
}

pub(super) struct Editor {
    frame: u64,
    task: Option<Task<()>>,
    source: Option<Arc<RgbaImage>>,
    preview: Option<Preview>,
    retired: Vec<Arc<RenderImage>>,
    history: History,
    brush: Brush,
    color: usize,
    width: usize,
    draft: Option<Stroke>,
    rendering: bool,
    queued: bool,
    failed: bool,
}

impl Editor {
    pub(super) fn new(
        frame: u64,
        receiver: oneshot::Receiver<RgbaImage>,
        cx: &mut Context<BrowserWindowView>,
    ) -> Self {
        let task = cx.spawn(async move |view, cx| {
            let image = receiver.await.ok();
            let _ = view.update(cx, |view, cx| {
                let Some(editor) = view.capture.editor.as_mut().filter(|e| e.frame == frame) else {
                    return;
                };
                editor.source = image.map(Arc::new);
                editor.failed = editor.source.is_none();
                editor.render_preview(cx);
                cx.notify();
            });
        });
        Self {
            frame,
            task: Some(task),
            source: None,
            preview: None,
            retired: Vec::new(),
            history: History::default(),
            brush: Brush::Arrow,
            color: 0,
            width: 1,
            draft: None,
            rendering: false,
            queued: false,
            failed: false,
        }
    }

    fn render_preview(&mut self, cx: &mut Context<BrowserWindowView>) {
        if self.rendering {
            self.queued = true;
            return;
        }
        let Some(source) = self.source.clone() else {
            return;
        };
        let edits = self.history.past.clone();
        let frame = self.frame;
        self.rendering = true;
        let work = cx.background_executor().spawn(async move {
            let (image, margin) = paint::raster(&source, &edits);
            let picture = Arc::new(RenderImage::new([image::Frame::new(image)]));
            Preview { picture, margin }
        });
        self.task = Some(cx.spawn(async move |view, cx| {
            let preview = work.await;
            let _ = view.update(cx, |view, cx| {
                let Some(editor) = view.capture.editor.as_mut().filter(|e| e.frame == frame) else {
                    return;
                };
                editor.rendering = false;
                if std::mem::take(&mut editor.queued) {
                    editor.render_preview(cx);
                } else if let Some(old) = editor.preview.replace(preview) {
                    editor.retired.push(old.picture);
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn release_old(&mut self, window: &mut Window) {
        for picture in self.retired.drain(..) {
            let _ = window.drop_image(picture);
        }
    }

    pub(super) fn close(mut self, window: &mut Window) {
        self.release_old(window);
        if let Some(preview) = self.preview {
            let _ = window.drop_image(preview.picture);
        }
    }

    fn ready(&self) -> bool {
        !self.rendering && self.preview.is_some() && self.draft.is_none()
    }

    fn change(&mut self, change: Change, cx: &mut Context<BrowserWindowView>) {
        self.history.push(change);
        self.render_preview(cx);
        cx.notify();
    }

    fn background(&mut self, backdrops: &[Backdrop], cx: &mut Context<BrowserWindowView>) {
        let next = match self.history.background() {
            None => backdrops.first().copied(),
            Some(current) => backdrops
                .iter()
                .position(|bg| current.start == bg.start && current.end == bg.end)
                .and_then(|index| backdrops.get(index + 1))
                .copied(),
        };
        self.change(Change::Background(next), cx);
    }

    fn start(&mut self, point: Dot, ink: Hsla) {
        let Some(image) = self.source.as_ref() else {
            return;
        };
        let nominal = (image.width().min(image.height()) as f32 / 150.).clamp(2., 12.);
        let width = nominal * [0.6, 1., 1.8][self.width];
        self.draft = Some(Stroke {
            brush: self.brush,
            points: vec![point],
            width,
            ink,
        });
    }

    fn finish(&mut self, point: Dot, cx: &mut Context<BrowserWindowView>) {
        if let Some(mut stroke) = self.draft.take() {
            stroke.extend(point);
            if stroke.usable() {
                self.change(Change::Stroke(stroke), cx);
            } else {
                cx.notify();
            }
        }
    }

    fn undo(&mut self, redo: bool, cx: &mut Context<BrowserWindowView>) {
        if self.draft.take().is_none() && self.history.undo(redo) {
            self.render_preview(cx);
        }
        cx.notify();
    }
}

impl BrowserWindowView {
    fn shot_export(&mut self, save: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.capture.editor.as_ref().filter(|e| e.ready()) else {
            return;
        };
        let Some(preview) = &editor.preview else {
            return;
        };
        let edit = CaptureEdit::Export {
            picture: preview.picture.clone(),
            save,
        };
        if self.host.capture_edit(&self.window_id, editor.frame, edit) {
            self.capture.ending = true;
            cx.notify();
        }
    }

    fn shot_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if !crate::keybindings::primary_held(&key.modifiers) || key.modifiers.alt {
            return;
        }
        match key.key.as_str() {
            "z" => {
                if let Some(editor) = self.capture.editor.as_mut() {
                    editor.undo(key.modifiers.shift, cx);
                }
            }
            "c" if !key.modifiers.shift => self.shot_export(false, cx),
            "s" if !key.modifiers.shift => self.shot_export(true, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}
