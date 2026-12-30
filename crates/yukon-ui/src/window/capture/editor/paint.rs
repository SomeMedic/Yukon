use gpui::Hsla;
use image::{Rgba, RgbaImage, imageops};

pub(super) type Dot = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Brush {
    #[default]
    Arrow,
    Pen,
    Box,
    Blur,
}

#[derive(Clone)]
pub(super) struct Stroke {
    pub brush: Brush,
    pub ink: Hsla,
    pub width: f32,
    pub points: Vec<Dot>,
}

#[derive(Clone, Copy)]
pub(super) struct Backdrop {
    pub start: Hsla,
    pub end: Hsla,
}

#[derive(Clone)]
pub(super) enum Change {
    Stroke(Stroke),
    Background(Option<Backdrop>),
}

#[derive(Default)]
pub(super) struct History {
    pub past: Vec<Change>,
    pub future: Vec<Change>,
}

impl History {
    pub fn push(&mut self, change: Change) {
        self.future.clear();
        self.past.push(change);
    }

    pub fn undo(&mut self, redo: bool) -> bool {
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        let Some(change) = from.pop() else {
            return false;
        };
        to.push(change);
        true
    }

    pub fn background(&self) -> Option<Backdrop> {
        self.past
            .iter()
            .rev()
            .find_map(|change| match change {
                Change::Background(bg) => Some(*bg),
                Change::Stroke(_) => None,
            })
            .flatten()
    }
}

impl Stroke {
    pub fn extend(&mut self, point: Dot) {
        if self.brush != Brush::Pen {
            self.points.truncate(1);
        } else if let Some(last) = self.points.last()
            && (point.0 - last.0).hypot(point.1 - last.1) < 0.5
        {
            return;
        }
        self.points.push(point);
    }

    pub fn usable(&self) -> bool {
        let (x, y) = self.points[0];
        let (end_x, end_y) = self.points[self.points.len() - 1];
        match self.brush {
            Brush::Pen => true,
            Brush::Arrow => (x - end_x).hypot(y - end_y) >= 1.,
            Brush::Box | Brush::Blur => (x - end_x).abs() >= 1. && (y - end_y).abs() >= 1.,
        }
    }

    pub fn path(&self) -> Vec<Dot> {
        let Some(&(x, y)) = self.points.last() else {
            return Vec::new();
        };
        let (from_x, from_y) = self.points[0];
        match self.brush {
            Brush::Pen => self.points.clone(),
            Brush::Box | Brush::Blur => vec![
                (from_x, from_y),
                (x, from_y),
                (x, y),
                (from_x, y),
                (from_x, from_y),
            ],
            Brush::Arrow => {
                let (dx, dy) = (x - from_x, y - from_y);
                let len = dx.hypot(dy).max(1.);
                let head = (self.width * 4.5).min(len * 0.45);
                let (dx, dy) = (dx * head / len, dy * head / len);
                vec![
                    (from_x, from_y),
                    (x, y),
                    (x - dx + dy * 0.6, y - dy - dx * 0.6),
                    (x, y),
                    (x - dx - dy * 0.6, y - dy + dx * 0.6),
                ]
            }
        }
    }

    fn paint(&self, image: &mut RgbaImage) {
        if self.brush == Brush::Blur {
            blur(image, self.points[0], self.points[self.points.len() - 1]);
            return;
        }
        let points = self.path();
        let ink = pixel(self.ink);
        let radius = self.width * 0.5;
        let mut last = points[0];
        stamp(image, last, radius, ink);
        for &(x, y) in &points[1..] {
            let (dx, dy) = (x - last.0, y - last.1);
            let steps = (dx.hypot(dy) / (radius * 0.45).max(0.65)).ceil() as usize;
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                stamp(image, (last.0 + dx * t, last.1 + dy * t), radius, ink);
            }
            last = (x, y);
        }
    }
}

fn stamp(image: &mut RgbaImage, (cx, cy): Dot, radius: f32, ink: Rgba<u8>) {
    let x_range = (cx - radius - 1.) as u32..((cx + radius + 1.).ceil() as u32).min(image.width());
    let y_range = (cy - radius - 1.) as u32..((cy + radius + 1.).ceil() as u32).min(image.height());
    for y in y_range {
        for x in x_range.clone() {
            let distance = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            let coverage = (radius + 0.5 - distance).clamp(0., 1.);
            if coverage > 0. {
                let under = image.get_pixel_mut(x, y);
                *under = blend(*under, ink, coverage);
            }
        }
    }
}

fn blur(image: &mut RgbaImage, a: Dot, b: Dot) {
    let (x, y) = (a.0.min(b.0) as u32, a.1.min(b.1) as u32);
    let r = (a.0.max(b.0).ceil() as u32).min(image.width());
    let bottom = (a.1.max(b.1).ceil() as u32).min(image.height());
    if x >= r || y >= bottom {
        return;
    }
    let (w, h) = (r - x, bottom - y);
    let area = imageops::crop_imm(image, x, y, w, h);
    let coarse = imageops::resize(
        &*area,
        w.div_ceil(6),
        h.div_ceil(6),
        imageops::FilterType::Triangle,
    );
    let softened = imageops::fast_blur(&coarse, 2.8);
    let result = imageops::resize(&softened, w, h, imageops::FilterType::Triangle);
    imageops::replace(image, &result, i64::from(x), i64::from(y));
}

fn pixel(ink: Hsla) -> Rgba<u8> {
    let rgb = ink.to_rgb();
    let value = |x: f32| (x * 255.).round() as u8;
    Rgba([value(rgb.b), value(rgb.g), value(rgb.r), 255])
}

fn blend(a: Rgba<u8>, b: Rgba<u8>, t: f32) -> Rgba<u8> {
    Rgba(std::array::from_fn(|i| {
        (f32::from(a[i]) * (1. - t) + f32::from(b[i]) * t).round() as u8
    }))
}

fn framed(image: &RgbaImage, bg: Backdrop) -> (RgbaImage, u32) {
    let (w, h) = image.dimensions();
    let margin = (w.min(h) / 10).clamp(12, 144);
    let width = w + 2 * margin;
    let height = h + 2 * margin;
    let (from, to) = (pixel(bg.start), pixel(bg.end));
    let mut result = RgbaImage::new(width, height);
    for (x, y, p) in result.enumerate_pixels_mut() {
        if (margin..w + margin).contains(&x) && (margin..h + margin).contains(&y) {
            continue;
        }
        let t = (x as f32 / width as f32 + y as f32 / height as f32) * 0.5;
        let dx = x.abs_diff(x.clamp(margin, w + margin));
        let offset = margin / 8;
        let dy = y.abs_diff(y.clamp(margin + offset, h + margin + offset));
        let edge = (dx as f32).hypot(dy as f32) / margin as f32;
        let shade = (1. - edge * 1.2).max(0.).powi(3) * 0.32;
        *p = blend(from, to, t);
        for channel in &mut p.0[..3] {
            *channel = (f32::from(*channel) * (1. - shade)) as u8;
        }
    }
    imageops::replace(&mut result, image, i64::from(margin), i64::from(margin));
    (result, margin)
}

pub(super) fn raster(base: &RgbaImage, edits: &[Change]) -> (RgbaImage, u32) {
    let mut image = base.clone();
    let mut background = None;
    for edit in edits {
        match edit {
            Change::Stroke(stroke) => stroke.paint(&mut image),
            Change::Background(bg) => background = *bg,
        }
    }
    if let Some(bg) = background {
        framed(&image, bg)
    } else {
        (image, 0)
    }
}
