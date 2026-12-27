use super::{Kind, Library, Problem, Scene, movie, playback, storage};
use crate::scale::px;
use gpui::{App, ImageSource, IntoElement, ObjectFit, RenderImage, RenderOnce, Window, img, prelude::*};
use std::{path::Path, sync::Arc};
use yukon_theme::BrowserTheme;

#[derive(Default)]
pub(super) enum Preview {
    #[default]
    Empty,
    Loading,
    Unavailable,
    Ready {
        poster: Arc<RenderImage>,
        glass: Option<Arc<RenderImage>>,
    },
}

fn load(path: &Path, kind: Kind, scene: Scene) -> Option<Preview> {
    let (pixels, _) = match kind {
        Kind::Gif => {
            let (Kind::Gif, bytes) = storage::read(path).ok()? else {
                return None;
            };
            playback::gif(&bytes)?.next_frame()?
        }
        Kind::Mp4 => movie::frames(path).ok()?.next()?,
    };
    let scale = (480. / pixels.width().max(pixels.height()) as f32).min(1.);
    let width = (pixels.width() as f32 * scale).round().max(1.) as u32;
    let height = (pixels.height() as f32 * scale).round().max(1.) as u32;
    let thumbnail = image::imageops::thumbnail(&pixels, width, height);
    let glass = if scene.is_lagoon() {
        let mut soft = image::imageops::blur(&thumbnail, 1.);
        for pixel in soft.pixels_mut() {
            for channel in &mut pixel.0[..3] {
                *channel = (*channel as f32 * yukon_theme::layout::home::CUSTOM_GLASS_BRIGHTNESS)
                    .round() as u8;
            }
        }
        Some(soft)
    } else {
        None
    };
    let render = |bitmap| Arc::new(RenderImage::new([image::Frame::new(bitmap)]));
    Some(Preview::Ready {
        poster: render(thumbnail),
        glass: glass.map(render),
    })
}

fn resolve(scene: Scene, glass: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    let lib = cx.try_global::<Library>()?;
    let slot = lib.slots[scene.0];
    let kind = slot.custom?;
    match &lib.previews[scene.0] {
        Preview::Ready {
            poster,
            glass: softened,
        } => {
            return Some(
                if glass {
                    softened.as_ref().unwrap_or(poster)
                } else {
                    poster
                }
                .clone(),
            );
        }
        Preview::Empty => {}
        _ => return None,
    }
    let path = scene.path(&lib.root);
    cx.global_mut::<Library>().previews[scene.0] = Preview::Loading;
    let ready = cx
        .background_executor()
        .spawn(async move { load(&path, kind, scene) });
    cx.spawn(async move |cx| {
        let preview = ready.await;
        cx.update(|cx| {
            let lib = cx.global_mut::<Library>();
            let current = &mut lib.slots[scene.0];
            if current.revision != slot.revision {
                return;
            }
            if preview.is_none() {
                current.error = Some(Problem::Decode);
            }
            lib.previews[scene.0] = preview.unwrap_or(Preview::Unavailable);
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

pub(crate) fn lagoon_glass(dark: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    resolve(Scene::new(BrowserTheme::Lagoon, dark), true, cx)
}

#[derive(IntoElement)]
pub(crate) struct Poster {
    pub(crate) theme: BrowserTheme,
    pub(crate) dark: bool,
    pub(crate) radius: f32,
}

impl RenderOnce for Poster {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let image = resolve(Scene::new(self.theme, self.dark), false, cx)
            .map(ImageSource::Render)
            .unwrap_or_else(|| crate::ntp::wallpaper(self.theme, self.dark).into());
        img(image)
            .size_full()
            .rounded(px(self.radius))
            .object_fit(ObjectFit::Cover)
    }
}
