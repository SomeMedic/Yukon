use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage};
use std::sync::{Arc, OnceLock};

pub(super) const WIDTH: i32 = 640;
pub(super) const HEIGHT: i32 = 384;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mask {
    Glow,
    Curtain,
    Cloud,
    Mist,
    Snow,
    Rain,
}

impl Mask {
    pub(super) fn wind(self) -> i32 {
        match self {
            Self::Snow => 30,
            Self::Rain => 62,
            _ => 0,
        }
    }

    pub(super) fn image(self) -> Arc<RenderImage> {
        static MASKS: [OnceLock<Arc<RenderImage>>; 6] = [const { OnceLock::new() }; 6];
        Arc::clone(MASKS[self as usize].get_or_init(|| {
            let image = match self {
                Self::Rain | Self::Snow => precipitation(self),
                Self::Glow => raster(96, 96, |u, v| {
                    let r = (u - 0.5).powi(2) + (v - 0.5).powi(2);
                    (1. - 4. * r).max(0.).powi(3)
                }),
                Self::Curtain => raster(512, 160, curtain),
                Self::Cloud => raster(288, 104, |u, v| vapor(u, v, true)),
                Self::Mist => raster(256, 96, |u, v| vapor(u, v, false)),
            };
            Arc::new(RenderImage::new([Frame::new(image)]))
        }))
    }
}

fn raster(w: u32, h: u32, density: impl Fn(f32, f32) -> f32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let u = x as f32 / (w - 1) as f32;
        let v = y as f32 / (h - 1) as f32;
        Rgba([0, 0, 0, (255. * density(u, v)).round() as u8])
    })
}

fn sample(x: u32, y: u32) -> f32 {
    let n = x.wrapping_mul(0xb5297a4d) ^ y.wrapping_mul(0x68e31da4);
    let n = (n ^ (n >> 15)).wrapping_mul(0x1b56c4e9);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}

fn noise(u: f32, v: f32) -> f32 {
    let x = u.floor() as i32;
    let y = v.floor() as i32;
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let dx = smooth(u - x as f32);
    let dy = smooth(v - y as f32);
    let row =
        |j: i32| sample(x as u32, j as u32) * (1. - dx) + sample((x + 1) as u32, j as u32) * dx;
    (1. - dy) * row(y) + dy * row(y + 1)
}

fn vapor(u: f32, v: f32, cloud: bool) -> f32 {
    let x = u * if cloud { 6.4 } else { 2.7 };
    let y = v * if cloud { 2.4 } else { 5.2 };
    let n = 0.54 * noise(x + 1.4, y)
        + 0.26 * noise(2.1 * x, 2.2 * y + 0.4)
        + 0.14 * noise(4.4 * x + 2.9, 4.2 * y)
        + 0.06 * noise(9.2 * x, 8.8 * y);
    let dy = if cloud { v - 0.59 } else { v - 0.5 };
    let thickness = if cloud && dy > 0. { 6.5 } else { 3. };
    let edge = (1. - (2. * u - 1.).powi(2) - thickness * dy * dy).max(0.);
    if cloud {
        (edge * (n + 0.48) - 0.51).clamp(0., 0.5) * 2.
    } else {
        edge.powi(2) * (0.25 + 1.2 * n)
    }
}

fn curtain(u: f32, v: f32) -> f32 {
    let x = u + (v - 0.5) * 0.095;
    let base = 0.58
        + 0.14 * (7. * x + 0.9).sin()
        + 0.075 * (21. * x).sin()
        + 0.022 * (45. * x + 0.7).cos();
    let height = base - v;
    let ray = 0.5 + 0.32 * noise(97. * x, 2.1) + 0.18 * noise(212. * x, 0.2);
    let diffuse = 0.21 + 0.13 * noise(x * 13., 3.4);
    let fade = if height < 0. { 0.038 } else { diffuse };
    let edge = (1. - (2. * u - 1.).powi(4)) * (v * 8.).min(1.) * ((1. - v) * 8.).min(1.);
    let rise = (u / 0.55).min(1.);
    edge * rise * rise * (3. - 2. * rise) * ray * (-(height / fade).abs()).exp()
}

fn precipitation(mask: Mask) -> RgbaImage {
    let snow = mask == Mask::Snow;
    let wind = mask.wind();
    let mut tile = vec![0u8; (WIDTH * HEIGHT) as usize];
    let index = |x: i32, y: i32| {
        let column = (x + y.div_euclid(HEIGHT) * wind).rem_euclid(WIDTH);
        (column + y.rem_euclid(HEIGHT) * WIDTH) as usize
    };
    for particle in 1..=if snow { 135 } else { 215 } {
        let x = sample(particle, 1) * WIDTH as f32;
        let y = sample(particle, 2) * HEIGHT as f32;
        let depth = sample(particle, 3);
        let opacity = 0.38 + 0.62 * depth;
        let length = if snow {
            1. + 1.2 * depth
        } else {
            3.5 + 6. * depth
        };
        let radius = length.ceil() as i32;
        for row in (y as i32 - radius)..=(y as i32 + radius) {
            let dy = row as f32 - y;
            let center = x - dy * wind as f32 / HEIGHT as f32;
            for col in (center as i32 - 2)..=(center as i32 + 2) {
                let dx = col as f32 - center;
                let coverage = if snow {
                    (1. - (dx * dx + dy * dy) / (length * length))
                        .max(0.)
                        .powi(2)
                } else {
                    let head = 0.5 * (1. + dy / length);
                    (1. - dx.abs()).max(0.) * head.clamp(0., 1.) * (length - dy).clamp(0., 1.)
                };
                let pixel = &mut tile[index(col, row)];
                *pixel = (*pixel).max((255. * coverage * opacity).round() as u8);
            }
        }
    }
    RgbaImage::from_fn((WIDTH + wind) as u32, (2 * HEIGHT) as u32, |x, y| {
        Rgba([0, 0, 0, tile[index(x as i32, y as i32)]])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precipitation_repeats_without_jumps_at_both_sides_of_the_wind_drift() {
        for mask in [Mask::Snow, Mask::Rain] {
            let image = mask.image();
            let stride = ((WIDTH + mask.wind()) * 4) as usize;
            let pixels = image.bgra8_bytes(0).unwrap();
            let (top, bottom) = pixels.split_at(stride * HEIGHT as usize);
            for (end, start) in top.chunks_exact(stride).zip(bottom.chunks_exact(stride)) {
                assert_eq!(
                    &end[mask.wind() as usize * 4..],
                    &start[..WIDTH as usize * 4]
                );
            }
        }
    }

    #[test]
    fn masks_are_shared_bounded_and_have_visible_detail() {
        let mut bytes = 0;
        for mask in [
            Mask::Glow,
            Mask::Curtain,
            Mask::Cloud,
            Mask::Mist,
            Mask::Rain,
            Mask::Snow,
        ] {
            let image = mask.image();
            assert!(Arc::ptr_eq(&image, &mask.image()));
            let data = image.bgra8_bytes(0).unwrap();
            let pixels = data.as_chunks::<4>().0;
            assert!(pixels.iter().any(|pixel| pixel[3] > 128));
            assert!(pixels.iter().any(|pixel| pixel[3] == 0));
            bytes += data.len();
        }
        assert!(bytes < 5 * 1024 * 1024);
    }
}
