use std::sync::Arc;

const MAX_SIDE: u32 = 16_384;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
pub(super) const DISPLAY: u32 = 1600;
pub(super) const TOLERANCE: u8 = 12;

#[derive(Clone)]
pub(super) struct Image {
    pub source: (u32, u32),
    pub width: u32,
    pub height: u32,
    pub bgra: Arc<[u8]>,
}

#[derive(Clone)]
pub(super) struct Difference {
    pub image: Image,
    pub changed: usize,
    pub exact: bool,
}

impl Image {
    pub(super) fn from_frame(width: u32, height: u32, mut bytes: Vec<u8>) -> Option<Self> {
        let longest = width.max(height);
        let pixels = u64::from(width) * u64::from(height);
        if pixels == 0
            || pixels > MAX_PIXELS
            || longest > MAX_SIDE
            || pixels * 4 != bytes.len() as u64
        {
            return None;
        }
        let source = (width, height);
        let scale = |side: u32| ((side * DISPLAY + longest / 2) / longest).max(1);
        let (width, height) = if longest > DISPLAY {
            (scale(width), scale(height))
        } else {
            source
        };
        for pixel in bytes.as_chunks_mut::<4>().0 {
            let white = 255 - pixel[3];
            if white != 0 {
                for channel in &mut pixel[..3] {
                    *channel = channel.saturating_add(white);
                }
                pixel[3] = 255;
            }
        }
        if longest > DISPLAY {
            bytes = shrink(&bytes, source, (width, height));
        }
        Some(Self {
            source,
            width,
            height,
            bgra: bytes.into(),
        })
    }

    pub(super) fn compare(&self, next: &Self, exact: bool) -> Option<Difference> {
        if self.source != next.source {
            return None;
        }
        let mut changed = 0;
        let threshold = if exact { 1 } else { TOLERANCE };
        let mut output = Vec::with_capacity(next.bgra.len());
        let mut mask = Vec::with_capacity(next.bgra.len() / 4);
        for (left, right) in self
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(next.bgra.as_chunks::<4>().0)
        {
            let different = (0..3).any(|i| left[i].abs_diff(right[i]) >= threshold);
            mask.push(different);
            changed += usize::from(different);
            let lightness =
                (u16::from(right[0]) + 5 * u16::from(right[1]) + 2 * u16::from(right[2])) / 16;
            let l = lightness as u8;
            output.extend_from_slice(&[l + 34, l + 23, l + 16, 255]);
        }
        if changed != 0 {
            highlight(&mut output, &mask, self.width as usize);
        }
        let image = Self {
            bgra: output.into(),
            ..next.clone()
        };
        Some(Difference {
            image,
            changed,
            exact,
        })
    }
}

fn coverage(index: u32, source: u32, destination: u32) -> impl Iterator<Item = (u32, u32)> + Clone {
    let start = index * source;
    let end = start + source;
    (start / destination..end.div_ceil(destination)).map(move |pixel| {
        let left = pixel * destination;
        let weight = end.min(left + destination) - start.max(left);
        (pixel, weight)
    })
}

fn shrink(bytes: &[u8], (w, h): (u32, u32), (width, height): (u32, u32)) -> Vec<u8> {
    let mut result = Vec::with_capacity((width * height * 4) as usize);
    let area = u64::from(w) * u64::from(h);
    for y in 0..height {
        let rows = coverage(y, h, height);
        for x in 0..width {
            let columns = coverage(x, w, width);
            let mut sum = [area / 2; 3];
            for (row, vertical) in rows.clone() {
                for (column, horizontal) in columns.clone() {
                    let offset = ((row * w + column) * 4) as usize;
                    let weight = u64::from(horizontal * vertical);
                    for i in 0..3 {
                        sum[i] += u64::from(bytes[offset + i]) * weight;
                    }
                }
            }
            result.extend(sum.map(|value| (value / area) as u8));
            result.push(255);
        }
    }
    result
}

fn highlight(out: &mut [u8], mask: &[bool], width: usize) {
    let mut horizontal = mask.to_vec();
    for (row, changed) in horizontal
        .chunks_exact_mut(width)
        .zip(mask.chunks_exact(width))
    {
        for (x, pixel) in changed.iter().enumerate() {
            if *pixel {
                row[x.saturating_sub(2)..(x + 3).min(width)].fill(true);
            }
        }
    }
    for (i, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if mask[i] {
            pixel.copy_from_slice(&[78, 40, 255, 255]);
        } else if horizontal[i]
            || (1..=2).any(|r| {
                i.checked_sub(r * width).is_some_and(|j| horizontal[j])
                    || horizontal.get(i + r * width) == Some(&true)
            })
        {
            pixel.copy_from_slice(&[56, 205, 255, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(w: u32, h: u32, data: [u8; 4]) -> Image {
        Image::from_frame(w, h, data.repeat((w * h) as usize)).unwrap()
    }

    #[test]
    fn rejects_empty_truncated_oversized_and_overflowing_inputs() {
        for (width, height, len) in [
            (0, 0, 0),
            (1, 1, 3),
            (1, 1, 5),
            (MAX_SIDE + 1, 1, 4),
            (MAX_SIDE, MAX_SIDE, 0),
            (u32::MAX, u32::MAX, 4),
        ] {
            assert!(Image::from_frame(width, height, vec![0; len]).is_none());
        }
    }

    #[test]
    fn downsampling_preserves_aspect_and_includes_the_last_pixel() {
        let mut bgra = [0, 0, 0, 255].repeat(3200 * 4);
        *bgra.iter_mut().rev().nth(1).unwrap() = 255;
        let scaled = Image::from_frame(3200, 4, bgra).unwrap();
        assert_eq!((scaled.width, scaled.height), (1600, 2));
        assert_eq!(scaled.bgra.len(), 1600 * 2 * 4);
        assert_eq!(&scaled.bgra[scaled.bgra.len() - 4..], &[0, 0, 64, 255]);
        let thin = image(1, MAX_SIDE, [0; 4]);
        assert_eq!((thin.width, thin.height), (1, DISPLAY));
        assert!(thin.bgra.iter().all(|v| *v == 255));
    }

    #[test]
    fn fractional_scale_weights_each_source_pixel_by_its_coverage() {
        let pixels = [0, 0, 0, 255, 255, 255, 255, 255].repeat(1200);
        let scaled = Image::from_frame(2400, 1, pixels).unwrap();
        let levels: Vec<_> = scaled
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .take(4)
            .map(|p| p[0])
            .collect();
        assert_eq!(levels, [85, 85, 170, 170]);
    }

    #[test]
    fn rejects_different_viewports_even_if_their_previews_match() {
        let first = image(1600, 1, [0; 4]);
        let second = image(1601, 1, [0; 4]);
        assert!(first.compare(&second, true).is_none());
    }

    #[test]
    fn noise_threshold_and_exact_matching_work_for_all_channels() {
        let base = image(1, 1, [22, 30, 52, 255]);
        for channel in 0..3 {
            let mut color = [22, 30, 52, 255];
            color[channel] += TOLERANCE - 1;
            let close = image(1, 1, color);
            assert_eq!(base.compare(&close, false).unwrap().changed, 0);
            let exact = base.compare(&close, true).unwrap();
            assert!(exact.exact);
            assert_eq!(exact.changed, 1);
            color[channel] += 1;
            assert_eq!(base.compare(&image(1, 1, color), false).unwrap().changed, 1);
        }
        assert_eq!(base.compare(&base, true).unwrap().changed, 0);
        let white = image(1, 1, [255; 4]);
        assert_eq!(
            white.compare(&image(1, 1, [0; 4]), true).unwrap().changed,
            0
        );
    }

    #[test]
    fn a_single_change_has_an_opaque_halo_without_wrapping_across_rows() {
        let base = image(8, 4, [255; 4]);
        let mut data = base.bgra.to_vec();
        data[8 * 4] = 0;
        let after = Image::from_frame(8, 4, data).unwrap();
        let delta = base.compare(&after, false).unwrap();
        assert_eq!(delta.changed, 1);
        let pixel = |i: usize| &delta.image.bgra[4 * i..4 * i + 4];
        assert_eq!(pixel(8), &[78, 40, 255, 255]);
        assert_eq!(pixel(0), &[56, 205, 255, 255]);
        assert_eq!(pixel(26), pixel(0));
        assert_ne!(pixel(7), pixel(0));
        assert_eq!(base.bgra[8 * 4], 255);
        assert_eq!(after.bgra[8 * 4], 0);
    }
}
