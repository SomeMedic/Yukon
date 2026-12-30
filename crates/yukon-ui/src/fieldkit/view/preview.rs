use super::*;
use crate::fieldkit::Preview;
use gpui::{ObjectFit, RenderImage, img};

struct Picture {
    title: String,
    detail: String,
    aspect: f32,
    image: Arc<RenderImage>,
}

#[derive(Default)]
pub(super) struct Gallery {
    pictures: Vec<Picture>,
    current: Option<usize>,
}

impl Gallery {
    pub(super) fn prepare(previews: Vec<Preview>) -> Option<Self> {
        if previews.len() > 3 || previews.is_empty() {
            return None;
        }
        let pictures = previews
            .into_iter()
            .map(|frame| {
                let (w, h) = (frame.width, frame.height);
                let area = w.checked_mul(h)?;
                if w > 8192
                    || h > 8192
                    || !(1..=16_777_216).contains(&area)
                    || frame.bgra.len() != area as usize * 4
                {
                    return None;
                }
                let data = image::RgbaImage::from_raw(w, h, frame.bgra.to_vec())?;
                Some(Picture {
                    title: frame.title,
                    detail: frame.detail,
                    aspect: h as f32 / w as f32,
                    image: Arc::new(RenderImage::new([image::Frame::new(data)])),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            pictures,
            current: None,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    pub(super) fn clear(&mut self, cx: &mut App) {
        self.current = None;
        if !self.is_empty() {
            let pictures = std::mem::take(&mut self.pictures);
            cx.defer(move |cx| {
                for picture in pictures {
                    cx.drop_image(picture.image, None);
                }
            });
        }
    }

    fn controls(&self, index: usize, ui: &Entity<Hub>, p: &Palette) -> AnyElement {
        let all = ui.clone();
        let count = self.pictures.len();
        let arrow = |forward: bool| {
            let ui = ui.clone();
            let (id, icon, title) = if forward {
                ("tools-preview-next", Icon::ChevronRight, t("Next"))
            } else {
                ("tools-preview-prev", Icon::ChevronLeft, t("Previous"))
            };
            IconButton::new(id, icon, p)
                .selector(id)
                .label(title)
                .on_click(move |_, _, cx| {
                    ui.update(cx, |hub, cx| {
                        let step = if forward { 1 } else { count - 1 };
                        hub.gallery.current = Some((index + step) % count);
                        cx.notify();
                    })
                })
        };
        div()
            .flex()
            .gap(px(space::S))
            .items_center()
            .child(
                PushButton::new("tools-preview-all", t("Show all"), p)
                    .selector("tools-preview-all")
                    .on_click(move |_, _, cx| {
                        all.update(cx, |hub, cx| {
                            hub.gallery.current = None;
                            cx.notify();
                        })
                    }),
            )
            .child(div().flex_1())
            .when(count > 1, |bar| {
                bar.child(arrow(false))
                    .child(
                        TextRole::Supporting
                            .apply(div())
                            .text_color(p.text_secondary)
                            .child(format!("{} / {}", index + 1, count)),
                    )
                    .child(arrow(true))
            })
            .into_any_element()
    }

    pub(super) fn render(
        &self,
        ui: &Entity<Hub>,
        p: &Palette,
        width: f32,
        height: f32,
    ) -> AnyElement {
        let small = width < tools::GRID_MIN_WIDTH && self.current.is_none();
        let inset = if small { space::XS } else { space::M };
        let height = if self.current.is_some() {
            height - tools::GALLERY_ZOOM_DETAILS
        } else {
            let count = self.pictures.len().max(1) as f32;
            let column = (width - 2. * space::L - (count - 1.) * space::S) / count - 2. * inset;
            let tallest = self
                .pictures
                .iter()
                .map(|p| column * p.aspect)
                .fold(0., f32::max);
            let available = (height - tools::GALLERY_DETAILS).min(tallest);
            if small {
                available.min(width * 0.42)
            } else {
                available
            }
        }
        .clamp(tools::GALLERY_MIN_HEIGHT, tools::GALLERY_MAX_HEIGHT);
        div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .when_some(self.current, |body, index| {
                body.child(self.controls(index, ui, p))
            })
            .child(
                div().flex().gap(px(space::S)).children(
                    self.pictures
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| self.current.is_none_or(|i| i == *index))
                        .map(|(i, picture)| {
                            let ui = ui.clone();
                            let selected = self.current.is_some();
                            let title = if small {
                                TextRole::Caption
                            } else {
                                TextRole::BodyStrong
                            };
                            ListRow::new(("tools-preview", i), p)
                                .debug_selector(move || format!("tools-preview-{i}"))
                                .label(format!("{} · {}", picture.title, picture.detail))
                                .on_click(move |_, _, cx| {
                                    ui.update(cx, |hub, cx| {
                                        hub.gallery.current = (!selected).then_some(i);
                                        cx.notify();
                                    })
                                })
                                .corner(radius::card())
                                .padding(inset, space::M)
                                .flex_1()
                                .min_w_0()
                                .selected(selected)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(space::XS))
                                        .child(
                                            title
                                                .apply(div())
                                                .text_color(p.text)
                                                .truncate()
                                                .child(picture.title.clone()),
                                        )
                                        .child(
                                            TextRole::Caption
                                                .apply(div())
                                                .text_color(p.text_secondary)
                                                .truncate()
                                                .child(picture.detail.clone()),
                                        )
                                        .child(
                                            div()
                                                .relative()
                                                .w_full()
                                                .h(px(height))
                                                .mt(px(space::S))
                                                .overflow_hidden()
                                                .rounded(px(radius::control()))
                                                .bg(p
                                                    .panel
                                                    .blend(p.divider.opacity(opacity::MARKER)))
                                                .child(
                                                    img(picture.image.clone())
                                                        .absolute()
                                                        .inset_0()
                                                        .size_full()
                                                        .max_w_full()
                                                        .max_h(px(height))
                                                        .object_fit(ObjectFit::Contain),
                                                ),
                                        ),
                                )
                        }),
                ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_incomplete_oversized_and_excess_frames_as_a_set() {
        let mut frame = Preview {
            title: String::new(),
            detail: String::new(),
            width: 2,
            height: 1,
            bgra: Arc::from([0u8; 8]),
        };
        let frames = vec![frame.clone(); 3];
        assert!(!Gallery::prepare(frames.clone()).unwrap().is_empty());
        assert!(Gallery::prepare(Vec::new()).is_none());
        assert!(Gallery::prepare(vec![frame.clone(); 4]).is_none());
        for width in [0, 1, 3, u32::MAX] {
            frame.width = width;
            assert!(Gallery::prepare(vec![frames[0].clone(), frame.clone()]).is_none());
        }
    }
}
