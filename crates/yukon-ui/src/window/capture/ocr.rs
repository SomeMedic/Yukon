use futures::channel::oneshot;
use gpui::{AnyElement, Context, Entity, Subscription, Task, Window, div, prelude::*};

use super::CaptureMsg;
use crate::i18n::t;
use crate::look::Look;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::sheets::{Dialog, dialog_actions, dialog_title, sheet_message};
use crate::primitives::text_input::{
    InputEvent, TextInput, focus_input, multiline_text_field, text_field_style,
};
use crate::primitives::tokens::{SheetSize, line_height, space};
use crate::scale::px;
use crate::window::browser_window::BrowserWindowView;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::place_at::PlaceAt;

pub(super) struct ResultView {
    field: Entity<TextInput>,
    message: Option<&'static str>,
    feedback: Option<&'static str>,
    focus: bool,
    _events: Subscription,
    _receive: Task<()>,
}

impl ResultView {
    pub(super) fn new(
        receiver: oneshot::Receiver<Result<String, &'static str>>,
        cx: &mut Context<BrowserWindowView>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextInput::new("", cx).multiline();
            field.set_label(t("Recognized text"));
            field.set_checks_spelling(false, cx);
            field
        });
        let events = cx.subscribe(&field, |view, input, event: &InputEvent, cx| {
            let Some(result) = view.capture.ocr.as_mut().filter(|r| r.field == input) else {
                return;
            };
            match event {
                InputEvent::Cancel => view.end_capture(),
                InputEvent::Changed { .. } => result.feedback = None,
                _ => return,
            }
            cx.notify();
        });
        let input = field.clone();
        let receive = cx.spawn(async move |this, cx| {
            let reply = receiver.await;
            let _ = this.update(cx, |view, cx| {
                let Some(result) = view.capture.ocr.as_mut().filter(|r| r.field == input) else {
                    return;
                };
                result.message = match reply {
                    Ok(Ok(text)) if !text.trim().is_empty() => {
                        input.update(cx, |field, cx| field.set_text(text, true, cx));
                        result.focus = true;
                        None
                    }
                    Ok(Ok(_)) => Some(t("No text found. Try a larger area or a clearer frame.")),
                    Ok(Err(message)) => Some(message),
                    Err(_) => Some(t("Could not recognize text on this device.")),
                };
                cx.notify();
            });
        });
        Self {
            field,
            message: Some(t("Recognizing text on this device…")),
            feedback: None,
            focus: false,
            _events: events,
            _receive: receive,
        }
    }

    pub(super) fn sync(
        &mut self,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<BrowserWindowView>,
    ) {
        self.field
            .update(cx, |field, cx| field.set_style(text_field_style(look), cx));
        if std::mem::take(&mut self.focus) {
            focus_input(&self.field, window, cx);
        }
    }
}

fn copy(field: &mut TextInput, cx: &mut Context<TextInput>) -> bool {
    if field.selection().is_empty() {
        field.select_all_text(cx);
    }
    field.copy_selection(cx)
}

pub(super) fn present(
    view: &BrowserWindowView,
    c: &Chrome,
    pane: Rect,
    cx: &Context<BrowserWindowView>,
) -> AnyElement {
    let Some(result) = &view.capture.ocr else {
        return div().into_any_element();
    };
    let p = c.p;
    let browser = cx.weak_entity();
    let mut dialog = Dialog::sheet("capture-ocr", SheetSize::M, p)
        .max_width(pane.w.max(0.))
        .selector("capture-ocr")
        .focus(view.capture.focus())
        .on_dismiss(move |window, cx| {
            let _ = browser.update(cx, |view, cx| view.capture(CaptureMsg::Cancel, window, cx));
        })
        .child(dialog_title(t("Recognized text"), None, None, p));
    let mut buttons = vec![
        PushButton::new("capture-ocr-close", t("Close"), p)
            .on_click(
                cx.listener(|view, _, window, cx| view.capture(CaptureMsg::Cancel, window, cx)),
            )
            .into_any_element(),
    ];
    if let Some(message) = result.message {
        dialog = dialog.child(sheet_message(
            p.text_secondary,
            "capture-ocr-status",
            message,
        ));
    } else {
        let input = result.field.clone();
        dialog = dialog.child(
            div().mt(px(space::L)).min_h_0().child(
                multiline_text_field(&input, p, false)
                    .h(px((pane.h * 0.4).min(line_height::PROSE_BODY * 14.))),
            ),
        );
        buttons.push(
            PushButton::new("capture-ocr-copy", t("Copy"), p)
                .selector("capture-ocr-copy")
                .kind(ButtonKind::Primary)
                .disabled(input.read(cx).text().is_empty())
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(result) = view.capture.ocr.as_mut().filter(|r| r.field == input) {
                        result.feedback = Some(if input.update(cx, copy) {
                            t("Copied")
                        } else {
                            t("Could not copy the text.")
                        });
                        cx.notify();
                    }
                }))
                .into_any_element(),
        );
    }
    div()
        .id("capture-ocr-overlay")
        .place_at(pane)
        .overflow_hidden()
        .occlude()
        .key_context("Capture")
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(dialog.child(dialog_actions(
            None,
            result.feedback.map(Into::into),
            buttons,
            p,
        )))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::support::Browser;
    use crate::window::capture::CaptureShown;
    use gpui::{ClipboardItem, TestAppContext};
    use std::sync::Arc;

    fn pending(
        browser: &Browser,
        cx: &mut TestAppContext,
    ) -> oneshot::Sender<Result<String, &'static str>> {
        browser.host.set_capture_shown(Some(CaptureShown {
            tab: browser.active(),
            frame: 42,
            current: true,
            picture: Some(Arc::new(gpui::RenderImage::new([image::Frame::new(
                image::RgbaImage::new(8, 6),
            )]))),
            picture_points: (800., 600.),
            lookup: None,
        }));
        browser.redraw(cx);
        let (send, receive) = oneshot::channel();
        browser
            .handle
            .update(cx, |view, _, cx| {
                view.capture.ocr = Some(ResultView::new(receive, cx));
                cx.notify();
            })
            .unwrap();
        browser.redraw(cx);
        assert!(browser.bounds(cx, "capture-ocr-status").is_some());
        assert!(browser.bounds(cx, "capture-ocr-copy").is_none());
        send
    }

    #[gpui::test]
    fn preview_shows_the_result_and_dismisses_from_the_focused_field(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        let send = pending(&browser, cx);
        send.send(Ok("Привет мир".to_owned())).unwrap();
        browser.redraw(cx);
        browser.click(cx, "capture-ocr-copy");
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("Привет мир")
        );
        browser.keys(cx, "escape");
        assert!(browser.bounds(cx, "capture-ocr").is_none());
        assert!(browser.view(cx, |view| view.capture.ocr.is_none()));
    }

    #[gpui::test]
    fn switching_tabs_cancels_the_waiting_preview(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        let first = browser.active();
        let second = browser.new_tab(cx, "https://example.org/");
        browser.activate_tab(cx, &first);
        let send = pending(&browser, cx);
        browser.activate_tab(cx, &second);
        browser.redraw(cx);
        assert!(send.send(Ok("private text".to_owned())).is_err());
        assert!(browser.view(cx, |view| view.capture.ocr.is_none()));
    }

    #[gpui::test]
    fn empty_and_failed_requests_offer_no_copy_and_can_be_closed(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        for reply in [Ok(String::new()), Err("unavailable")] {
            let send = pending(&browser, cx);
            send.send(reply).unwrap();
            browser.redraw(cx);
            assert!(browser.bounds(cx, "capture-ocr-status").is_some());
            assert!(browser.bounds(cx, "capture-ocr-copy").is_none());
            browser.keys(cx, "escape");
            browser.redraw(cx);
            assert!(browser.view(cx, |view| view.capture.ocr.is_none()));
        }
    }

    #[gpui::test]
    fn copying_is_explicit_and_respects_the_selected_unicode_range(cx: &mut TestAppContext) {
        cx.write_to_clipboard(ClipboardItem::new_string("before".to_owned()));
        let input = cx.new(|cx| {
            let mut field = TextInput::new("", cx).multiline();
            field.set_text("Yukon\nПривет мир", true, cx);
            field
        });
        let copied = |cx: &TestAppContext| cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied(cx).as_deref(), Some("before"));
        input.update(cx, |field, cx| {
            field.perform_text_command("moveToEndOfDocument:", cx);
            field.perform_text_command("moveWordBackwardAndModifySelection:", cx);
            assert!(copy(field, cx));
        });
        assert_eq!(copied(cx).as_deref(), Some("мир"));
        input.update(cx, |field, cx| {
            field.perform_text_command("moveToBeginningOfDocument:", cx);
            assert!(copy(field, cx));
        });
        assert_eq!(copied(cx).as_deref(), Some("Yukon\nПривет мир"));
        cx.simulate_clipboard_refusing_writes(true);
        input.update(cx, |field, cx| {
            field.set_text("changed", true, cx);
            assert!(!copy(field, cx));
        });
        assert_eq!(copied(cx).as_deref(), Some("Yukon\nПривет мир"));
    }
}
