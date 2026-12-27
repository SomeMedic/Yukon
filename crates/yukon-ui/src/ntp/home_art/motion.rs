use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use gpui::{
    AnyElement, Bounds, Easing, ObjectFit, Pixels, RenderImage, TimedTransformation,
    Transformation, canvas, div, point, prelude::*, radians, size,
};
use image::{Frame, Rgba, RgbaImage};
use yukon_theme::{BrowserTheme, RgbaColor};

const ART_WIDTH: f32 = 640.;
const ART_HEIGHT: f32 = 400.;
const MAX_FPS: f32 = 24.;

pub(crate) fn wallpaper_motion(theme: BrowserTheme, dark: bool, top: f32) -> AnyElement {
    let source = super::wallpaper(theme, dark);
    div()
        .absolute()
        .top(px(top))
        .left_0()
        .right_0()
        .bottom_0()
        .overflow_hidden()
        .child(
            canvas(
                move |frame, window, cx| {
                    if cx.reduce_motion() || !window.is_visible() || !drawable(frame) {
                        return None;
                    }
                    let image = source.use_render_image(window, cx)?;
                    Some(ObjectFit::Cover.get_bounds(frame, image.size(0)))
                },
                move |frame, art, window, cx| {
                    let Some(art) = art else { return };
                    let clip = frame.intersect(&window.content_mask().bounds);
                    if !drawable(clip) {
                        return;
                    }
                    lights(theme, dark, |light| {
                        let bounds = light.bounds(art);
                        if !bounds.intersects(&clip) {
                            return;
                        }
                        if let Err(error) = window.paint_animated_image_mask(
                            bounds,
                            light.mask.image(),
                            0,
                            light.animation(art),
                            hsla(light.color),
                            cx,
                        ) {
                            log::debug!("wallpaper light unavailable: {error}");
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn drawable(frame: Bounds<Pixels>) -> bool {
    frame.size.width > Pixels::ZERO && frame.size.height > Pixels::ZERO
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mask {
    Glow,
    Water,
    Cloud,
    Ripple,
}

impl Mask {
    fn image(self) -> Arc<RenderImage> {
        static MASKS: [OnceLock<Arc<RenderImage>>; 4] = [const { OnceLock::new() }; 4];
        MASKS[self as usize]
            .get_or_init(|| {
                let (width, height) = match self {
                    Self::Glow => (64, 64),
                    Self::Water => (160, 96),
                    Self::Cloud => (220, 28),
                    Self::Ripple => (96, 12),
                };
                let image = RgbaImage::from_fn(width, height, |x, y| {
                    let u = 2. * x as f32 / (width - 1) as f32 - 1.;
                    let v = 2. * y as f32 / (height - 1) as f32 - 1.;
                    let alpha = self.coverage(u, v).clamp(0., 1.);
                    Rgba([0, 0, 0, (alpha * 255.).round() as u8])
                });
                Arc::new(RenderImage::new([Frame::new(image)]))
            })
            .clone()
    }

    fn coverage(self, x: f32, y: f32) -> f32 {
        let falloff = (1. - x * x - y * y).max(0.);
        match self {
            Self::Glow => falloff * falloff * falloff,
            Self::Water => caustic(x * 4.8, y * 2.8) * falloff,
            Self::Cloud => {
                let ridge =
                    (1. - x.abs()) * (0.64 + 0.1 * (16. * x).sin() + 0.05 * (35. * x).cos());
                let bottom = 0.27 * (1. - x * x) + 0.04 * (21. * x).sin();
                ((y + ridge).min(bottom - y) * 12.).clamp(0., 1.) * (1. - x.powi(8))
            }
            Self::Ripple => {
                let thickness = (1. - x.abs()) * (0.68 + 0.1 * (13. * x).cos());
                ((thickness - (y + 0.06 * (19. * x).sin()).abs()) * 5.).max(0.)
            }
        }
    }
}

fn caustic(u: f32, v: f32) -> f32 {
    let x = u + (2. * v + u).sin() * 0.13;
    let y = v + (2.6 * u - v).cos() * 0.15;
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for row in -1..=1 {
        for col in -1..=1 {
            let i = x.floor() + col as f32;
            let j = y.floor() + row as f32;
            let dx = i + 0.5 + 0.36 * (i * 37. + j * 11.).sin() - x;
            let dy = j + 0.5 + 0.36 * (i * 17. - j * 31.).cos() - y;
            let d = dx * dx + dy * dy;
            second = second.min(first.max(d));
            first = first.min(d);
        }
    }
    (1. - (second.sqrt() - first.sqrt()) * 7.).max(0.).powi(2)
}

#[derive(Clone, Copy, Debug)]
struct Light {
    mask: Mask,
    center: [f32; 2],
    extent: [f32; 2],
    drift: [f32; 2],
    angle: f32,
    color: RgbaColor,
    alpha: [f32; 2],
    period: f32,
}

impl Light {
    fn bounds(self, art: Bounds<Pixels>) -> Bounds<Pixels> {
        let dx = art.size.width / ART_WIDTH;
        let dy = art.size.height / ART_HEIGHT;
        let [x, y] = self.center;
        let [w, h] = self.extent;
        Bounds::new(
            art.origin + point(dx * (x - w / 2.), dy * (y - h / 2.)),
            size(dx * w, dy * h),
        )
    }

    fn animation(self, art: Bounds<Pixels>) -> TimedTransformation {
        let offset = point(
            art.size.width * (self.drift[0] / ART_WIDTH),
            art.size.height * (self.drift[1] / ART_HEIGHT),
        );
        let direction = Transformation::rotate(radians(self.angle));
        TimedTransformation::new(Duration::from_secs_f32(self.period))
            .from(
                direction
                    .with_translation(point(-offset.x, -offset.y))
                    .with_alpha(self.alpha[0]),
            )
            .to(direction.with_translation(offset).with_alpha(self.alpha[1]))
            .with_easing(Easing::EaseInOut)
            .alternate()
            .with_max_fps(MAX_FPS)
    }
}

fn lights(theme: BrowserTheme, dark: bool, draw: impl FnMut(Light)) {
    match theme {
        BrowserTheme::Lagoon => lagoon(dark, draw),
        BrowserTheme::Carbon => carbon(dark, draw),
        BrowserTheme::Canoe => canoe(dark, draw),
    }
}

fn pulse(index: usize, low: f32, high: f32) -> [f32; 2] {
    if index.is_multiple_of(2) {
        [low, high]
    } else {
        [high, low]
    }
}

fn lagoon(dark: bool, mut draw: impl FnMut(Light)) {
    let ice = BrowserTheme::Lagoon
        .colors(true)
        .accent
        .mix(RgbaColor::WHITE, 0.65);
    for (n, (center, extent, angle)) in [
        ([346., 209.], [133., 65.], -0.51),
        ([450., 134.], [95., 58.], -0.61),
        ([266., 260.], [125., 60.], -0.54),
        ([489., 66.], [92., 52.], -0.54),
    ]
    .into_iter()
    .enumerate()
    {
        draw(Light {
            mask: Mask::Water,
            center,
            extent,
            angle,
            drift: [3.2, -2.2],
            color: ice,
            alpha: pulse(n, 0.025, if dark { 0.29 } else { 0.47 }),
            period: 5.7 + n as f32 * 0.8,
        });
        draw(Light {
            mask: Mask::Glow,
            center,
            extent,
            angle,
            drift: [-12., 7.],
            color: ice,
            alpha: pulse(n, 0.016, if dark { 0.095 } else { 0.16 }),
            period: 8.8 + n as f32 * 1.27,
        });
    }
    for i in 0..64 {
        let k = i as f32 + 0.5;
        let v = (k * 0.618_034).fract();
        let u = (k * 0.414_214).fract();
        let power = (k * 0.754_878).fract();
        let x = if dark { 16. + 92. * u } else { 6. + 219. * u };
        let y = 8. + (1. - u * 0.45) * v * 208.;
        let strength = if dark { 0.43 } else { 0.82 } * (1. - 0.42 * v);
        draw(Light {
            mask: Mask::Glow,
            center: [x, y],
            extent: [3.2 + power * 6.4, 0.85 + 1.65 * power],
            drift: [1.5 + 2. * power, -0.8],
            angle: -0.32 - 0.24 * v,
            color: ice,
            alpha: pulse(i, 0., strength),
            period: 1.7 + 3.7 * power,
        });
    }
}

fn carbon(dark: bool, mut draw: impl FnMut(Light)) {
    let color = BrowserTheme::Carbon.colors(dark).accent;
    let edges = [
        ([540., 168.5], [620., 69.8]),
        ([540., 198.], [620., 117.3]),
        ([540., 224.2], [620., 180.2]),
        ([500., 252.], [620., 198.4]),
        ([500., 260.9], [620., 219.]),
        ([460., 279.4], [620., 239.1]),
        ([460., 287.9], [620., 260.9]),
        ([420., 300.4], [620., 283.9]),
        ([420., 309.7], [620., 310.1]),
        ([420., 321.8], [620., 340.3]),
        ([420., 337.1], [620., 381.9]),
        ([380., 346.4], [500., 386.7]),
        ([300., 344.4], [380., 367.3]),
        ([220., 354.8], [300., 379.8]),
    ];
    for (i, ([x0, y0], [x1, y1])) in edges.into_iter().enumerate() {
        let dx: f32 = x1 - x0;
        let dy: f32 = y1 - y0;
        let span = dx.hypot(dy);
        let phase = (i as f32 * 0.381_966).fract();
        let beam = Light {
            mask: Mask::Glow,
            center: [
                (x0 + x1) * 0.5,
                (y0 + y1) * 0.5 + if dark { 0. } else { 0.6 },
            ],
            extent: [span * 0.72, 3.8],
            drift: [dx * 0.35, dy * 0.35],
            angle: dy.atan2(dx),
            color: if dark {
                color.mix(RgbaColor::WHITE, 0.65)
            } else {
                RgbaColor::WHITE
            },
            alpha: pulse(i, 0.04, if dark { 0.48 } else { 0.75 }),
            period: 7.6 + phase * 6.8,
        };
        draw(Light {
            extent: [span * 0.92, 20.],
            color,
            alpha: pulse(i, 0.008, if dark { 0.11 } else { 0.13 }),
            ..beam
        });
        draw(beam);
    }
}

fn canoe(dark: bool, mut draw: impl FnMut(Light)) {
    let moonlight = BrowserTheme::Canoe.colors(true).text;
    let sky = if dark {
        BrowserTheme::Canoe
            .colors(true)
            .panel
            .mix(BrowserTheme::Carbon.colors(true).accent, 0.38)
    } else {
        BrowserTheme::Canoe.colors(false).panel
    };
    draw(Light {
        mask: Mask::Glow,
        center: [505., 77.],
        extent: [220., 220.],
        drift: [0., 0.],
        angle: 0.,
        color: moonlight,
        alpha: if dark { [0.03, 0.105] } else { [0.016, 0.083] },
        period: 12.8,
    });
    for (i, (center, extent, distance)) in [
        ([398., 68.], [92., 10.], 38.),
        ([479., 135.], [98., 12.], 34.),
        ([376., 161.], [67., 6.5], 24.),
    ]
    .into_iter()
    .enumerate()
    {
        draw(Light {
            mask: Mask::Cloud,
            center,
            extent,
            drift: [distance, -1.5],
            angle: -0.025,
            color: sky,
            alpha: pulse(i, 0.17, if dark { 0.6 } else { 0.76 }),
            period: 34. + i as f32 * 9.5,
        });
    }
    if dark {
        for (i, center) in [
            [376., 76.],
            [392., 53.],
            [416., 122.],
            [423., 75.],
            [439., 24.],
            [448., 134.],
            [466., 10.],
            [487., 154.],
            [528., 9.],
            [557., 14.],
            [569., 90.],
            [584., 71.],
        ]
        .into_iter()
        .enumerate()
        {
            let radius = 2.4 + (i % 4) as f32 * 0.64;
            draw(Light {
                mask: Mask::Glow,
                center,
                extent: [radius, radius],
                drift: [0., 0.],
                angle: 0.,
                color: moonlight,
                alpha: pulse(i, 0., 0.72),
                period: 3.2 + (i * 7 % 13) as f32 * 0.52,
            });
        }
    } else {
        for (i, angle) in [0.51_f32, 0.76, 1.03].into_iter().enumerate() {
            let direction = [-angle.cos(), angle.sin()];
            draw(Light {
                mask: Mask::Glow,
                center: [505. + 110. * direction[0], 77. + 110. * direction[1]],
                extent: [203., 17. + i as f32 * 14.],
                drift: [4., 1.],
                angle: -angle,
                color: RgbaColor::WHITE,
                alpha: pulse(i, 0., 0.23),
                period: 12. + i as f32 * 3.4,
            });
        }
    }
    for i in 0..28 {
        let k = i as f32;
        let depth = (k * 0.618_034).fract();
        let across = (k * 0.414_214).fract();
        let y = 347. + 51. * depth;
        let reflection = i % 3 == 0;
        let x = if reflection {
            (if dark { 378. } else { 220. }) + (across - 0.5) * (22. + 45. * depth)
        } else if i % 4 == 0 {
            550. + 53. * across
        } else {
            20. + 350. * across
        };
        draw(Light {
            mask: Mask::Ripple,
            center: [x, if x > 500. { 381. + 13. * depth } else { y }],
            extent: [12. + 33. * depth, 1.2 + 1.5 * depth],
            drift: [3. + 6. * across, 0.42],
            angle: 0.,
            color: if reflection || !dark { moonlight } else { sky },
            alpha: pulse(i, 0., if reflection { 0.68 } else { 0.38 }),
            period: 3.3 + 4.2 * across,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_scenes_keep_lights_registered_to_the_covered_art() {
        let art = Bounds::new(
            point(gpui::px(-180.), gpui::px(30.)),
            size(gpui::px(1280.), gpui::px(800.)),
        );
        for theme in BrowserTheme::ALL {
            for dark in [false, true] {
                let mut count = 0;
                lights(theme, dark, |light| {
                    count += 1;
                    let projected = light.bounds(art);
                    let center = projected.center();
                    assert!((f32::from(center.x) + 180. - 2. * light.center[0]).abs() < 0.001);
                    assert!((f32::from(center.y) - 30. - 2. * light.center[1]).abs() < 0.001);
                    assert!(light.color.is_finite() && drawable(projected));
                    assert!(light.period >= 1.5);
                    assert!(light.alpha.iter().all(|a| (0.0..=1.0).contains(a)));
                    assert_ne!(light.alpha[0], light.alpha[1]);
                    match theme {
                        BrowserTheme::Lagoon => {
                            assert!(light.center[0] < 500. && light.center[1] < 290.)
                        }
                        BrowserTheme::Carbon => {
                            assert!(light.center[0] > 440. || light.center[1] > 300.)
                        }
                        BrowserTheme::Canoe => {
                            assert!(light.center[0] > 350. || light.center[1] > 340.)
                        }
                    }
                });
                assert!((1..=80).contains(&count));
            }
        }
    }

    #[test]
    fn four_static_masks_are_shared_and_transparent_at_the_edges() {
        for mask in [Mask::Glow, Mask::Cloud, Mask::Ripple, Mask::Water] {
            let image = mask.image();
            assert!(Arc::ptr_eq(&image, &mask.image()));
            let data = image.bgra8_bytes(0).unwrap();
            assert!(data.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 128));
            for step in -20..=20 {
                let v = step as f32 / 20.;
                for edge in [-1., 1.] {
                    assert_eq!(mask.coverage(edge, v), 0.);
                    assert_eq!(mask.coverage(v, edge), 0.);
                }
            }
        }
    }

    struct Wallpaper;

    impl gpui::Render for Wallpaper {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            div()
                .size_full()
                .child(super::super::home_backdrop(BrowserTheme::Carbon, true))
        }
    }

    #[gpui::test]
    fn only_visible_wallpapers_animate_and_never_request_ui_redraws(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, WindowVisibility};

        let handle: gpui::AnyWindowHandle = cx.add_window(|_, _| Wallpaper).into();
        let demand = |cx: &mut gpui::TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                let frames = window.pending_frame_demand();
                (frames.scene_animation, frames.next_frame_callbacks)
            })
            .unwrap()
        };
        cx.update(|cx| cx.set_reduce_motion(false));
        demand(cx);
        cx.run_until_parked();
        assert_eq!(demand(cx), (true, 0));
        cx.update(|cx| cx.set_reduce_motion(true));
        assert_eq!(demand(cx), (false, 0));
        cx.simulate_window_visibility_change(handle, WindowVisibility::Hidden);
        cx.update(|cx| cx.set_reduce_motion(false));
        assert_eq!(demand(cx), (false, 0));
        cx.simulate_window_visibility_change(handle, WindowVisibility::Visible);
        assert_eq!(demand(cx), (true, 0));
    }
}
