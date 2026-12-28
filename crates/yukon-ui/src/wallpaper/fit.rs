use super::Scene;
use crate::scale::px;
use gpui::{
    App, Bounds, Corners, DevicePixels, Div, ObjectFit, Pixels, RenderImage, Size, Window, canvas,
    div, point, prelude::*, size,
};
use image::{Frame, Rgba, RgbaImage};
use std::sync::{Arc, OnceLock};
use yukon_theme::BrowserTheme;

pub(crate) fn bounds(
    frame: Bounds<Pixels>,
    source: Size<DevicePixels>,
    custom: bool,
) -> Bounds<Pixels> {
    if frame.is_empty() || source.width.0 <= 0 || source.height.0 <= 0 {
        return Bounds::new(frame.origin, Size::default());
    }
    let mut art = ObjectFit::Contain.get_bounds(frame, source);
    if !custom {
        art.origin = frame.bottom_right() - art.size.into();
    }
    art
}

const SAMPLES: usize = 256;
const DEPTH: usize = 8;

fn extension(image: &RenderImage, side: bool, end: bool) -> Option<Arc<RenderImage>> {
    let pixels = image.bgra8_bytes(0)?;
    let dimensions = image.size(0);
    let w = dimensions.width.0 as usize;
    let h = dimensions.height.0 as usize;
    let mut sums = [[0u32; 4]; SAMPLES + 1];
    for i in 0..SAMPLES {
        let (x, y) = if side {
            (if end { w - 1 } else { 0 }, (h - 1) * i / (SAMPLES - 1))
        } else {
            ((w - 1) * i / (SAMPLES - 1), if end { h - 1 } else { 0 })
        };
        let offset = (y * w + x) * 4;
        sums[i + 1] = std::array::from_fn(|c| sums[i][c] + u32::from(pixels[offset + c]));
    }
    let (width, height) = if side {
        (DEPTH, SAMPLES)
    } else {
        (SAMPLES, DEPTH)
    };
    let strip = RgbaImage::from_fn(width as u32, height as u32, |x, y| {
        let (i, d) = if side {
            (y as usize, x as usize)
        } else {
            (x as usize, y as usize)
        };
        let depth = if end { d } else { DEPTH - 1 - d };
        let radius = depth * (depth + 2);
        let a = i.saturating_sub(radius);
        let b = (i + radius + 1).min(SAMPLES);
        Rgba(std::array::from_fn(|c| {
            ((sums[b][c] - sums[a][c]) / (b - a) as u32) as u8
        }))
    });
    Some(Arc::new(RenderImage::new([Frame::new(strip)])))
}

const SCENE_DEPTH: u32 = 384;

fn scenery(image: &RenderImage, scene: Scene, side: bool) -> Option<Arc<RenderImage>> {
    let pixels = image.bgra8_bytes(0)?;
    let dimensions = image.size(0);
    let w = dimensions.width.0 as u32;
    let h = dimensions.height.0 as u32;
    let canoe = scene == Scene::new(BrowserTheme::Canoe, false)
        || scene == Scene::new(BrowserTheme::Canoe, true);
    let (width, height) = if side {
        (SCENE_DEPTH, h)
    } else {
        (w, SCENE_DEPTH)
    };
    let strip = RgbaImage::from_fn(width, height, |x, y| {
        let d = 1. - (if side { x } else { y }) as f32 / (SCENE_DEPTH - 1) as f32;
        let (sx, sy) = if side {
            let reach = if scene.is_lagoon() {
                0.31
            } else if canoe {
                0.22
            } else {
                0.035
            };
            let lift = if scene.is_lagoon() {
                y as f32 * d * (0.75 - 0.3 * y as f32 / h as f32)
            } else {
                0.
            };
            (
                ((w - 1) as f32 * d * reach).round() as u32,
                y - lift.round() as u32,
            )
        } else if canoe {
            (x, ((h - 1) as f32 * d * 0.4).round() as u32)
        } else {
            let (reach, drift) = if scene.is_lagoon() {
                (0.42, 0.3)
            } else {
                (0.085, 0.14)
            };
            (
                (x as f32 * (1. - drift * d)).round() as u32,
                ((h - 1) as f32 * d * reach).round() as u32,
            )
        };
        let offset = 4 * (sy * w + sx) as usize;
        let sky_edge = w * 3 / 5;
        if canoe && !side && sx > sky_edge {
            let sky_x = sky_edge.saturating_sub(sx - sky_edge);
            let sky_offset = 4 * (sy * w + sky_x) as usize;
            let blend = (d * 8.).min(1.);
            return Rgba(std::array::from_fn(|c| {
                let start = pixels[offset + c] as f32;
                let sky = pixels[sky_offset + c] as f32;
                (start + (sky - start) * blend).round() as u8
            }));
        }
        Rgba(std::array::from_fn(|c| pixels[offset + c]))
    });
    Some(Arc::new(RenderImage::new([Frame::new(strip)])))
}

fn margin_texture(
    mut rect: Bounds<Pixels>,
    art: Bounds<Pixels>,
    side: bool,
    stock: bool,
) -> Bounds<Pixels> {
    if stock {
        if side {
            let extra = (art.size.width * 0.32 - rect.size.width).max(Pixels::ZERO);
            rect.origin.x -= extra;
            rect.size.width += extra;
        } else {
            let extra = (art.size.height * 0.48 - rect.size.height).max(Pixels::ZERO);
            rect.origin.y -= extra;
            rect.size.height += extra;
        }
    }
    let pad = if stock {
        SCENE_DEPTH as f32
    } else {
        DEPTH as f32
    } - 2.;
    if side {
        let inset = rect.size.width / pad;
        rect.origin.x -= inset;
        rect.size.width += inset * 2.;
    } else {
        let inset = rect.size.height / pad;
        rect.origin.y -= inset;
        rect.size.height += inset * 2.;
    }
    rect
}

fn paint(
    window: &mut Window,
    frame: Bounds<Pixels>,
    image: Arc<RenderImage>,
    stock: Option<Scene>,
    radius: Pixels,
) {
    let art = bounds(frame, image.size(0), stock.is_none());
    if art.is_empty() {
        return;
    }
    let side = frame.size.width - art.size.width > frame.size.height - art.size.height;
    let mut corners = Corners::all(radius);
    let mut draw = |rect, source, corners, texture| {
        if let Err(error) = window.paint_image(rect, source, corners, texture, 0, false) {
            log::debug!("wallpaper unavailable: {error}");
        }
    };
    for end in [false, true] {
        let gap = match (side, end) {
            (true, false) => art.left() - frame.left(),
            (true, true) => frame.right() - art.right(),
            (false, false) => art.top() - frame.top(),
            (false, true) => frame.bottom() - art.bottom(),
        };
        if gap <= gpui::px(0.001) {
            continue;
        }
        let strip = if let Some(scene) = stock {
            static EDGES: [[OnceLock<Option<Arc<RenderImage>>>; 2]; 6] =
                [const { [const { OnceLock::new() }; 2] }; 6];
            EDGES[scene.0][side as usize]
                .get_or_init(|| scenery(&image, scene, side))
                .clone()
        } else {
            extension(&image, side, end)
        };
        let Some(strip) = strip else { continue };
        let depth = (gap + gpui::px(1.)).max(radius * 2.);
        let mut edge = Corners::default();
        let inner = (radius - gap).max(Pixels::ZERO);
        let rect = if side {
            if end {
                edge.top_right = radius;
                edge.bottom_right = radius;
                corners.top_right = inner;
                corners.bottom_right = inner;
            } else {
                edge.top_left = radius;
                edge.bottom_left = radius;
                corners.top_left = inner;
                corners.bottom_left = inner;
            }
            Bounds::new(
                point(
                    if end {
                        frame.right() - depth
                    } else {
                        frame.left()
                    },
                    frame.top(),
                ),
                size(depth, frame.size.height),
            )
        } else {
            if end {
                edge.bottom_left = radius;
                edge.bottom_right = radius;
                corners.bottom_left = inner;
                corners.bottom_right = inner;
            } else {
                edge.top_left = radius;
                edge.top_right = radius;
                corners.top_left = inner;
                corners.top_right = inner;
            }
            Bounds::new(
                point(
                    frame.left(),
                    if end {
                        frame.bottom() - depth
                    } else {
                        frame.top()
                    },
                ),
                size(frame.size.width, depth),
            )
        };
        draw(
            rect,
            margin_texture(rect, art, side, stock.is_some()),
            edge,
            strip,
        );
    }
    draw(art, art, corners, image);
}

fn surface(
    stock: Option<Scene>,
    radius: f32,
    resolve: impl FnOnce(&mut Window, &mut App) -> Option<Arc<RenderImage>> + 'static,
) -> Div {
    div().size_full().child(
        canvas(
            move |_, window, cx| resolve(window, cx),
            move |frame, image, window, _| {
                if let Some(image) = image {
                    paint(window, frame, image, stock, px(radius));
                }
            },
        )
        .size_full(),
    )
}

pub(crate) fn still(theme: BrowserTheme, dark: bool, radius: f32) -> Div {
    surface(Some(Scene::new(theme, dark)), radius, move |window, cx| {
        crate::ntp::wallpaper(theme, dark).use_render_image(window, cx)
    })
}

pub(super) fn rendered(image: Arc<RenderImage>, stock: Option<Scene>, radius: f32) -> Div {
    surface(stock, radius, move |_, _| Some(image))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn resizing_never_clips_stretches_or_misaligns_the_frame() {
        for (w, h) in [
            (1420., 660.),
            (800., 860.),
            (1360., 852.),
            (811.5, 543.25),
            (800., 450.),
        ] {
            let window = Bounds::new(point(px(14.), px(33.)), size(px(w), px(h)));
            for (iw, ih) in [(1920u32, 1080u32), (540, 960), (1, 1)] {
                let source = size(DevicePixels(iw as i32), DevicePixels(ih as i32));
                for custom in [true, false] {
                    let fit = bounds(window, source, custom);
                    let eps = px(0.001);
                    assert!(fit.left() + eps >= window.left() && fit.top() + eps >= window.top());
                    assert!(
                        fit.right() <= window.right() + eps
                            && fit.bottom() <= window.bottom() + eps
                    );
                    let (width, height) = (fit.size.width, fit.size.height);
                    assert!((width - height * (iw as f32 / ih as f32)).abs() < eps);
                    assert!((width - px(w)).abs() < eps || (height - px(h)).abs() < eps);
                    let anchor = |area: &Bounds<Pixels>| {
                        if custom {
                            area.center()
                        } else {
                            area.bottom_right()
                        }
                    };
                    let delta = anchor(&fit) - anchor(&window);
                    assert!(delta.x.abs() < eps && delta.y.abs() < eps);
                }
            }
        }
    }

    #[test]
    fn no_geometry_before_media_or_viewport_is_ready() {
        let window = Bounds::new(point(px(10.), px(5.)), size(px(800.), px(600.)));
        assert!(bounds(window, Size::default(), false).is_empty());
        assert!(
            bounds(
                Bounds::default(),
                size(DevicePixels(1), DevicePixels(1)),
                true
            )
            .is_empty()
        );
    }

    #[test]
    fn canoe_sky_meets_the_tree_at_the_seam_without_repeating_the_moon() {
        let image = RenderImage::new([Frame::new(RgbaImage::from_fn(13, 11, |x, y| {
            Rgba([x as u8, y as u8, 73, 255])
        }))]);
        for dark in [false, true] {
            let upper = scenery(&image, Scene::new(BrowserTheme::Canoe, dark), false).unwrap();
            let pixels = upper.bgra8_bytes(0).unwrap();
            assert_eq!(&pixels[pixels.len() - 4..], &[12, 0, 73, 255]);
            assert_eq!(&pixels[48..52], &[2, 4, 73, 255]);
        }
    }

    #[test]
    fn stock_extensions_meet_the_first_scanline_and_clamp_to_the_atlas_interior() {
        let image = RenderImage::new([Frame::new(RgbaImage::from_fn(13, 11, |x, y| {
            Rgba([x as u8, y as u8, 73, 255])
        }))]);
        let rect = Bounds::new(point(px(7.), px(4.)), size(px(120.), px(300.)));
        for scene in (0..6).map(Scene) {
            let side = scenery(&image, scene, true).unwrap();
            let upper = scenery(&image, scene, false).unwrap();
            let at = (SCENE_DEPTH as usize - 1) * 4;
            assert_eq!(&side.bgra8_bytes(0).unwrap()[at..at + 4], &[0, 0, 73, 255]);
            assert_eq!(
                &upper.bgra8_bytes(0).unwrap()[13 * at..13 * at + 4],
                &[0, 0, 73, 255]
            );
        }
        for stock in [true, false] {
            let left = margin_texture(rect, rect, true, stock);
            assert!(left.left() < rect.left() && left.right() > rect.right());
            let top = margin_texture(rect, rect, false, stock);
            assert!(top.top() < rect.top() && top.bottom() > rect.bottom());
        }
    }

    #[test]
    fn margin_seams_follow_the_corresponding_media_edges() {
        let image = RenderImage::new([Frame::new(RgbaImage::from_fn(16, 12, |x, y| {
            Rgba([x as u8, y as u8, 73, 255])
        }))]);
        for end in [false, true] {
            let near = if end { 0 } else { DEPTH - 1 };
            let side = extension(&image, true, end).unwrap();
            let upper = extension(&image, false, end).unwrap();
            for i in [0, SAMPLES - 1] {
                let a = 4 * (i * DEPTH + near);
                let b = 4 * (near * SAMPLES + i);
                let (x, y) = if i == 0 { (0, 0) } else { (15, 11) };
                assert_eq!(
                    &side.bgra8_bytes(0).unwrap()[a..a + 4],
                    &[if end { 15 } else { 0 }, y, 73, 255]
                );
                assert_eq!(
                    &upper.bgra8_bytes(0).unwrap()[b..b + 4],
                    &[x, if end { 11 } else { 0 }, 73, 255]
                );
            }
        }
    }
}
