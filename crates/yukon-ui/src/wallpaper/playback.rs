mod replay;
#[cfg(test)]
mod tests;

use super::{Kind, Library, Scene, movie, storage};
use crate::primitives::{ambient, theme_bridge::hsla};
use crate::scale::px;
use futures::{SinkExt, StreamExt, channel::mpsc};
use gpui::{
    AnyElement, App, Context, IntoElement, ObjectFit, RenderImage, RenderOnce, SharedString,
    StyleRefinement, Subscription, Task, Window, div, img, prelude::*,
};
use image::{AnimationDecoder, Frame, ImageDecoder, RgbaImage, codecs::gif::GifDecoder};
use std::{io::Cursor, path::PathBuf, sync::Arc, time::Duration};
use yukon_theme::{BrowserTheme, layout::home::CARBON_RADIUS};

type Picture = (Arc<RenderImage>, Duration);
const MAX_FPS: u64 = 24;

#[derive(Default)]
struct ReplayBudget(Arc<()>);

impl gpui::Global for ReplayBudget {}

impl ReplayBudget {
    fn acquire(&mut self) -> Option<Arc<()>> {
        const ACTIVE_LIMIT: usize = 2;
        (Arc::strong_count(&self.0) <= ACTIVE_LIMIT).then(|| self.0.clone())
    }
}

pub(super) struct Gif<'a>(image::Frames<'a>);

pub(super) fn gif(bytes: &[u8]) -> Option<Gif<'_>> {
    if bytes.last() != Some(&0x3b) {
        return None;
    }
    let mut decoder = GifDecoder::new(Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 4096 * 2304 {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 << 20);
    decoder.set_limits(limits).ok()?;
    Some(Gif(decoder.into_frames()))
}

impl Gif<'_> {
    pub(super) fn next_frame(&mut self) -> Option<(RgbaImage, Duration)> {
        let frame = self.0.next()?.ok()?;
        let (ms, denom) = frame.delay().numer_denom_ms();
        let delay = if ms <= 10 * denom {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(u64::from(ms / denom))
        };
        let mut pixels = frame.into_buffer();
        if pixels.width().max(pixels.height()) > 1920 {
            let scale = 1920.0 / pixels.width().max(pixels.height()) as f32;
            pixels = image::imageops::thumbnail(
                &pixels,
                ((pixels.width() as f32 * scale).round() as u32).max(1),
                ((pixels.height() as f32 * scale).round() as u32).max(1),
            );
        }
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Some((pixels, delay))
    }
}

#[derive(Clone, PartialEq)]
struct Source {
    scene: Scene,
    custom: Option<(PathBuf, Kind)>,
    revision: usize,
    still: bool,
    round: bool,
}

fn decode(source: &Source, mut lease: Option<Arc<()>>, mut send: impl FnMut(Picture) -> bool) {
    let mut deliver = |pixels: RgbaImage, delay| {
        send((Arc::new(RenderImage::new([Frame::new(pixels)])), delay)) && !source.still
    };
    let bytes: std::borrow::Cow<'_, [u8]> = match &source.custom {
        Some((path, Kind::Gif)) => {
            let Ok((Kind::Gif, bytes)) = storage::read(path) else {
                return;
            };
            bytes.into()
        }
        Some((path, Kind::Mp4)) => loop {
            let Ok(movie) = movie::frames(path) else {
                return;
            };
            let mut frames = 0;
            for (pixels, delay) in movie {
                frames += 1;
                if !deliver(pixels, delay) {
                    return;
                }
            }
            if frames < 2 {
                return;
            }
        },
        None => source.scene.animation().into(),
    };
    let mut recorder = lease.as_ref().map(|_| replay::Recorder::new());
    loop {
        let Some(mut decoder) = gif(&bytes) else {
            return;
        };
        let mut frames = 0;
        while let Some((image, delay)) = decoder.next_frame() {
            frames += 1;
            if recorder
                .as_mut()
                .is_some_and(|cache| cache.capture(&image, delay).is_none())
            {
                recorder = None;
                lease = None;
            }
            if !deliver(image, delay) {
                return;
            }
        }
        if frames < 2 {
            return;
        }
        if let Some(replay) = recorder.take().and_then(replay::Recorder::finish) {
            drop(decoder);
            drop(bytes);
            replay.play(deliver);
            return;
        }
        drop(lease.take());
    }
}

struct Player {
    frame: Option<Arc<RenderImage>>,
    task: Option<Task<()>>,
    _visibility: Subscription,
}

impl Player {
    fn new(source: Source, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let task = window.is_visible().then(|| Self::play(source.clone(), cx));
        let visibility = cx.observe_window_visibility(window, move |player, visible, _, cx| {
            player.task = (visible.is_visible() && (!source.still || player.frame.is_none()))
                .then(|| Self::play(source.clone(), cx));
        });
        Self {
            frame: None,
            task,
            _visibility: visibility,
        }
    }

    fn play(source: Source, cx: &mut Context<Self>) -> Task<()> {
        let (mut tx, mut rx) = mpsc::channel::<Picture>(0);
        let lease = if source.still || matches!(source.custom, Some((_, Kind::Mp4))) {
            None
        } else {
            cx.default_global::<ReplayBudget>().acquire()
        };
        let decoder = std::thread::Builder::new()
            .name("yukon-wallpaper".into())
            .spawn(move || {
                decode(&source, lease, |frame| {
                    futures::executor::block_on(tx.send(frame)).is_ok()
                });
            });
        if let Err(error) = decoder {
            log::warn!("wallpaper decoder unavailable: {error}");
        }
        cx.spawn(async move |view, cx| {
            let executor = cx.background_executor().clone();
            let mut deadline = executor.now();
            while let Some((image, delay)) = rx.next().await {
                let now = executor.now();
                if now < deadline {
                    executor.timer(deadline - now).await;
                }
                if view
                    .update(cx, |player, cx| {
                        player.frame = Some(image);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                deadline = (deadline
                    + delay.max(Duration::from_micros(1_000_000_u64.div_ceil(MAX_FPS))))
                .max(executor.now());
            }
        })
    }
}

fn draw(source: &Source, window: &mut Window, cx: &mut App) -> AnyElement {
    let key = SharedString::from(format!(
        "wallpaper-stream-{}-{}-{}-{}",
        source.scene.0,
        source.custom.is_some(),
        source.revision,
        source.still,
    ));
    let player = window.use_keyed_state(key, cx, |window, cx| {
        Player::new(source.clone(), window, cx)
    });
    let Some(image) = player.read(cx).frame.clone() else {
        return gpui::Empty.into_any_element();
    };
    img(image)
        .size_full()
        .object_fit(ObjectFit::Cover)
        .when(source.round, |item| item.rounded(px(CARBON_RADIUS)))
        .into_any_element()
}

#[derive(IntoElement)]
struct Layer {
    theme: BrowserTheme,
    dark: bool,
    top: f32,
    private: bool,
}

impl RenderOnce for Layer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            theme,
            dark,
            top,
            private,
        } = self;
        let Some(library) = cx.try_global::<Library>() else {
            return crate::ntp::wallpaper_motion(theme, dark, top);
        };
        let scene = Scene::new(theme, dark);
        let slot = library.slots[scene.0];
        let still = cx.reduce_motion();
        if still && slot.custom.is_none() {
            return gpui::Empty.into_any_element();
        }
        let source = Source {
            scene,
            custom: slot.custom.map(|kind| (scene.path(&library.root), kind)),
            revision: slot.revision,
            still,
            round: theme == BrowserTheme::Carbon && !private,
        };
        let round = source.round;
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(top))
            .bottom_0()
            .overflow_hidden()
            .child(ambient::isolated(
                "wallpaper-player",
                StyleRefinement::default().size_full(),
                source,
                draw,
            ))
            .when(slot.custom.is_some(), |layer| {
                let (angle, near, far) =
                    yukon_theme::layout::home::custom_wallpaper_wash(theme, dark);
                layer.child(
                    div()
                        .absolute()
                        .inset_0()
                        .when(round, |wash| wash.rounded(px(CARBON_RADIUS)))
                        .bg(gpui::linear_gradient(
                            angle,
                            gpui::linear_color_stop(hsla(near), 0.34),
                            gpui::linear_color_stop(hsla(far), 1.0),
                        )),
                )
            })
            .into_any_element()
    }
}

pub(crate) fn layer(theme: BrowserTheme, dark: bool, top: f32, private: bool) -> AnyElement {
    Layer {
        theme,
        dark,
        top,
        private,
    }
    .into_any_element()
}
