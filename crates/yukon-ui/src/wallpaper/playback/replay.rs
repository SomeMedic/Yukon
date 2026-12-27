use image::RgbaImage;
use std::time::Duration;

const MAX_FRAMES: usize = 256;
const MAX_BYTES: usize = 20 << 20;
const MAX_CANVAS: usize = 8 << 20;

type Color = [u8; 4];

struct Palette {
    colors: Vec<Color>,
    recent: [u8; 4096],
}

impl Palette {
    fn index(&mut self, color: Color) -> Option<u8> {
        let slot = (u32::from_ne_bytes(color).wrapping_mul(0x9e3779b9) >> 20) as usize;
        let recent = self.recent[slot];
        if self.colors.get(usize::from(recent)) == Some(&color) {
            return Some(recent);
        }
        let index = if let Some(index) = self.colors.iter().position(|&c| c == color) {
            index as u8
        } else {
            let index = u8::try_from(self.colors.len()).ok()?;
            self.colors.push(color);
            index
        };
        self.recent[slot] = index;
        Some(index)
    }
}

struct Change {
    delay: Duration,
    runs: Box<[u8]>,
}

impl Change {
    fn capture(
        before: &RgbaImage,
        after: &RgbaImage,
        delay: Duration,
        palette: &mut Palette,
        limit: usize,
    ) -> Option<Self> {
        if before.dimensions() != after.dimensions() {
            return None;
        }
        let (old, _) = before.as_raw().as_chunks::<4>();
        let (new, _) = after.as_raw().as_chunks::<4>();
        let mut runs = Vec::new();
        let mut start = 0;
        let mut pos = 0;
        while pos < new.len() {
            if pos + 16 <= new.len() && old[pos..pos + 16] == new[pos..pos + 16] {
                pos += 16;
                continue;
            }
            if old[pos] == new[pos] {
                pos += 1;
                continue;
            }
            let mut skip = pos - start;
            while skip >= 255 {
                runs.push(255);
                skip -= 255;
            }
            runs.push(skip as u8);
            let len = runs.len();
            runs.push(0);
            let end = (pos + 255).min(new.len());
            while pos < end && old[pos] != new[pos] {
                runs.push(palette.index(new[pos])?);
                pos += 1;
            }
            if runs.len() > limit {
                return None;
            }
            runs[len] = (runs.len() - len - 1) as u8;
            start = pos;
        }
        Some(Self {
            delay,
            runs: runs.into_boxed_slice(),
        })
    }

    fn apply(&self, canvas: &mut RgbaImage, colors: &[Color]) {
        let (pixels, _) = canvas.as_flat_samples_mut().samples.as_chunks_mut::<4>();
        let mut cursor = 0;
        let mut rest = self.runs.as_ref();
        while let Some((&skip, tail)) = rest.split_first() {
            cursor += usize::from(skip);
            rest = tail;
            if skip == 255 {
                continue;
            }
            let count = usize::from(rest[0]);
            let (indices, tail) = rest[1..].split_at(count);
            for (pixel, &index) in pixels[cursor..cursor + count].iter_mut().zip(indices) {
                *pixel = colors[usize::from(index)];
            }
            cursor += count;
            rest = tail;
        }
    }
}

pub(super) struct Recorder {
    first: Option<(RgbaImage, Duration)>,
    last: Option<RgbaImage>,
    changes: Vec<Change>,
    palette: Palette,
    remaining: usize,
}

impl Recorder {
    pub(super) fn new() -> Self {
        Self {
            first: None,
            last: None,
            changes: Vec::new(),
            palette: Palette {
                colors: Vec::with_capacity(256),
                recent: [0; 4096],
            },
            remaining: MAX_BYTES,
        }
    }

    pub(super) fn capture(&mut self, image: &RgbaImage, delay: Duration) -> Option<()> {
        if image.as_raw().len() > MAX_CANVAS || self.changes.len() + 1 >= MAX_FRAMES {
            return None;
        }
        let Some((first, _)) = &self.first else {
            self.first = Some((image.clone(), delay));
            return Some(());
        };
        let change = Change::capture(
            self.last.as_ref().unwrap_or(first),
            image,
            delay,
            &mut self.palette,
            self.remaining,
        )?;
        self.remaining -= change.runs.len();
        self.changes.push(change);
        match self.last.as_mut() {
            Some(last) => last.as_mut().copy_from_slice(image.as_raw()),
            None => self.last = Some(image.clone()),
        }
        Some(())
    }

    pub(super) fn finish(mut self) -> Option<Replay> {
        let (first, delay) = self.first?;
        let canvas = self.last?;
        let seam = Change::capture(&canvas, &first, delay, &mut self.palette, self.remaining)?;
        self.changes.insert(0, seam);
        Some(Replay {
            canvas,
            colors: self.palette.colors,
            changes: self.changes,
        })
    }
}

pub(super) struct Replay {
    canvas: RgbaImage,
    colors: Vec<Color>,
    changes: Vec<Change>,
}

impl Replay {
    pub(super) fn play(mut self, mut send: impl FnMut(RgbaImage, Duration) -> bool) {
        for change in self.changes.iter().cycle() {
            change.apply(&mut self.canvas, &self.colors);
            if !send(self.canvas.clone(), change.delay) {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests;
