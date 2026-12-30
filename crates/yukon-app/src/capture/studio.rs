use std::sync::Arc;

use gpui::RenderImage;
use image::{ImageEncoder, RgbaImage};
use yukon_state::WindowId;
use yukon_ui::host_data::HostTopics;
use yukon_ui::i18n::t;
use yukon_ui::window::capture::{CaptureEdit, CaptureMode};

use super::{
    COPIED_SYMBOL, FAILED_SYMBOL, NOT_CAPTURED, PAGES, PageCapture, copied_message, copy_png_here,
};
use crate::coordinator::AppCoordinator;
use crate::counted::prepare_in_background;

fn encode(mut bgra: RgbaImage) -> Option<Vec<u8>> {
    for pixel in bgra.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            &bgra,
            bgra.width(),
            bgra.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(png)
}

fn encode_picture(picture: Arc<RenderImage>) -> Option<Vec<u8>> {
    let size = picture.size(0);
    let image = RgbaImage::from_raw(
        size.width.0 as u32,
        size.height.0 as u32,
        picture.bgra8_bytes(0)?.into_owned(),
    )?;
    encode(image)
}

impl AppCoordinator {
    pub(crate) fn edit_capture_in(&self, window: &WindowId, frame: u64, edit: CaptureEdit) -> bool {
        let state = self.shown_state();
        let Some(active) = state.active_tab(window.as_str()).cloned() else {
            return false;
        };
        if active.is_incognito()
            || active.live.loading
            || active.live.discarded
            || active.live.peek
            || state
                .window(window.as_str())
                .is_none_or(|w| w.profile_id != active.profile_id)
            || self.bridge.lock().capture.tab_of(window).as_ref() != Some(&active.id)
        {
            return false;
        }
        let executor = self.background_executor.get();
        let weak = self.weak();
        let window = window.clone();
        match edit {
            CaptureEdit::Select(rect, send) => {
                let Some(shown) =
                    self.bridge
                        .lock()
                        .capture
                        .freeze(&window, frame, CaptureMode::Shot)
                else {
                    return false;
                };
                let image =
                    prepare_in_background(executor, "shot-crop", move || shown.crop_bgra(rect));
                self.spawn(async move {
                    if let Ok(Some(image)) = image.await {
                        let _ = send.send(image);
                    }
                });
            }
            CaptureEdit::Recognize(rect, send) => {
                let Some(shown) =
                    self.bridge
                        .lock()
                        .capture
                        .freeze(&window, frame, CaptureMode::Ocr)
                else {
                    return false;
                };
                let png = prepare_in_background(executor, "ocr-crop", move || {
                    shown.crop_bgra(rect).and_then(encode)
                });
                self.spawn(async move {
                    let Ok(Some(png)) = png.await else {
                        let _ = send.send(Err(t("Couldn't capture the page")));
                        return;
                    };
                    let Some(app) = weak.upgrade() else { return };
                    if send.is_canceled()
                        || !app
                            .bridge
                            .lock()
                            .capture
                            .editing(&window, frame, CaptureMode::Ocr)
                    {
                        return;
                    }
                    let result =
                        crate::fieldkit::ocr::recognize(&app, &window, &active.id, frame, png)
                            .await;
                    if app
                        .bridge
                        .lock()
                        .capture
                        .editing(&window, frame, CaptureMode::Ocr)
                    {
                        let _ = send.send(result);
                    }
                });
            }
            CaptureEdit::Export { picture, save } => {
                let ended = {
                    let capture = &mut self.bridge.lock().capture;
                    if !capture.editing(&window, frame, CaptureMode::Shot) {
                        return false;
                    }
                    capture.end_showing(&window, frame)
                };
                let Some(ended) = ended else { return false };
                if let Some(engine) = self.engine() {
                    engine.release_capture(frame);
                }
                self.signal.emit(HostTopics::PAGE | HostTopics::PICTURES);
                let source = self.capture_source(&ended.tab);
                let png =
                    prepare_in_background(executor, "shot-export", move || encode_picture(picture));
                self.spawn(async move {
                    let result = png.await.ok().flatten();
                    let Some(app) = weak.upgrade() else { return };
                    let state = app.shown_state();
                    if state
                        .window(window.as_str())
                        .is_none_or(|w| w.profile_id != active.profile_id)
                    {
                        return;
                    }
                    if let Some(png) = result {
                        app.deliver_shot(&window, source, png, save).await;
                    } else {
                        app.capture_toast(&window, NOT_CAPTURED.to_owned(), FAILED_SYMBOL, None);
                    }
                });
            }
        }
        true
    }

    async fn deliver_shot(
        &self,
        window: &WindowId,
        source: Option<super::save::CaptureSource>,
        png: Vec<u8>,
        save: bool,
    ) {
        if save {
            if let Some(action) = self.keep_capture(window, source, png) {
                self.capture_toast_command(&action);
            } else {
                self.capture_toast(window, super::SAVE_FAILED.to_owned(), FAILED_SYMBOL, None);
            }
            return;
        }
        let copy = !self.hidden_instance() && PAGES.reaches_system_clipboard(self);
        match copy_png_here(self, png, copy).await {
            Ok(image) => {
                let action = self.keep_capture(window, source, image.png);
                let title = copied_message(copy);
                self.capture_toast(
                    window,
                    format!("{title}\n{} × {}", image.width, image.height),
                    COPIED_SYMBOL,
                    action,
                );
            }
            Err(_) => self.capture_toast(window, NOT_CAPTURED.to_owned(), FAILED_SYMBOL, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::TabId;
    use yukon_ui::window::capture::{CaptureRect, CaptureShown};

    fn frame() -> CaptureShown {
        let image = RgbaImage::from_fn(16, 10, |x, y| image::Rgba([x as u8, y as u8, 99, 255]));
        CaptureShown {
            tab: TabId::new("source"),
            frame: 2,
            current: true,
            picture: Some(Arc::new(RenderImage::new([image::Frame::new(image)]))),
            picture_points: (8., 5.),
            lookup: None,
        }
    }

    #[test]
    fn only_selected_pixels_reach_the_png_and_colors_round_trip() {
        let rect = CaptureRect {
            x: 2.,
            y: 1.,
            w: 4.,
            h: 2.,
        };
        let cropped = frame().crop_bgra(rect).unwrap();
        assert_eq!(cropped.dimensions(), (8, 4));
        let encoded = encode(cropped).unwrap();
        let decoded = image::load_from_memory(&encoded).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0).0, [99, 2, 4, 255]);
        assert_eq!(decoded.get_pixel(7, 3).0, [99, 5, 11, 255]);
    }

    #[test]
    fn an_element_extending_outside_the_viewport_is_clamped() {
        let frame = frame();
        let rect = CaptureRect {
            x: -1.,
            y: 3.,
            w: 5.,
            h: 10.,
        };
        assert_eq!(frame.crop_bgra(rect).unwrap().dimensions(), (8, 4));
        let mut invalid = frame.clone();
        invalid.current = false;
        assert!(invalid.crop_bgra(rect).is_none());
        invalid.current = true;
        invalid.picture = Some(Arc::new(RenderImage::new(Vec::new())));
        assert!(invalid.crop_bgra(rect).is_none());
        for x in [9., -10., f32::NAN, f32::INFINITY] {
            assert!(frame.crop_bgra(CaptureRect { x, ..rect }).is_none());
        }
    }
}
