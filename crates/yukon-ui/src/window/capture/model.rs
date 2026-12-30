use std::sync::Arc;

use yukon_state::{TabId, WindowId};

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureCommand {
    End(WindowId),
    Scrolled(WindowId),
    Refresh(WindowId),
    Lookup {
        window: WindowId,
        ask: u64,
        point: (f32, f32),
    },
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum CaptureMode {
    #[default]
    Copy,
    Shot,
    Ocr,
}

pub enum CaptureEdit {
    Select(
        CaptureRect,
        futures::channel::oneshot::Sender<image::RgbaImage>,
    ),
    Recognize(
        CaptureRect,
        futures::channel::oneshot::Sender<Result<String, &'static str>>,
    ),
    Export {
        picture: Arc<gpui::RenderImage>,
        save: bool,
    },
}

pub const SMALLEST_DRAG: f32 = 30.0;
pub const DRAG_SLOP: f32 = 4.0;
pub const MOST_REFRESHES: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureMsg {
    Toggle,
    Cancel,
}

#[derive(Clone)]
pub struct CaptureShown {
    pub tab: TabId,
    pub frame: u64,
    pub current: bool,
    pub picture: Option<Arc<gpui::RenderImage>>,
    pub picture_points: (f32, f32),
    pub lookup: Option<CaptureLookup>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptureLookup {
    pub ask: u64,
    pub point: (f32, f32),
    pub blocks: Vec<CaptureRect>,
    pub best: Option<usize>,
    pub timed_out: bool,
}

impl CaptureShown {
    pub fn crop_bgra(&self, rect: CaptureRect) -> Option<image::RgbaImage> {
        let picture = self.picture.as_ref()?;
        if !self.current || picture.frame_count() != 1 {
            return None;
        }
        let size = picture.size(0);
        let (width, height) = (size.width.0 as u32, size.height.0 as u32);
        let bounds = |start: f32, extent: f32, points: f32, pixels: u32| {
            if ![start, extent, points].into_iter().all(f32::is_finite)
                || points <= 0.
                || extent <= 0.
            {
                return None;
            }
            let scale = f64::from(pixels) / f64::from(points);
            let edge = |x: f32| (f64::from(x) * scale).round().clamp(0., f64::from(pixels)) as u32;
            let (from, to) = (edge(start), edge(start + extent));
            (to > from).then_some((from, to))
        };
        let (x, right) = bounds(rect.x, rect.w, self.picture_points.0, width)?;
        let (y, bottom) = bounds(rect.y, rect.h, self.picture_points.1, height)?;
        let count = u64::from(right - x) * u64::from(bottom - y);
        if count > 32 * 1024 * 1024 || (right - x).max(bottom - y) > 16_096 {
            return None;
        }
        let bytes = picture.bgra8_bytes(0)?;
        let mut out = Vec::with_capacity(count as usize * 4);
        for row in y..bottom {
            let start = (row as usize * width as usize + x as usize) * 4;
            out.extend_from_slice(bytes.get(start..start + (right - x) as usize * 4)?);
        }
        image::RgbaImage::from_raw(right - x, bottom - y, out)
    }

    pub fn is_up(&self) -> bool {
        self.picture.is_some()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaptureRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl CaptureRect {
    pub fn spanning(from: (f32, f32), to: (f32, f32), bounds: (f32, f32)) -> CaptureRect {
        let left = from.0.min(to.0).clamp(0.0, bounds.0);
        let top = from.1.min(to.1).clamp(0.0, bounds.1);
        let right = from.0.max(to.0).clamp(0.0, bounds.0);
        let bottom = from.1.max(to.1).clamp(0.0, bounds.1);
        CaptureRect {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    }

    pub fn copies(&self) -> bool {
        self.w > SMALLEST_DRAG && self.h > SMALLEST_DRAG
    }

    pub fn at(point: (f32, f32)) -> CaptureRect {
        CaptureRect {
            x: point.0,
            y: point.1,
            w: 0.0,
            h: 0.0,
        }
    }

    pub fn contains(&self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.0 < self.x + self.w
            && point.1 >= self.y
            && point.1 < self.y + self.h
    }

    pub fn matches(&self, other: &CaptureRect) -> bool {
        (self.x - other.x).abs() < 1.0
            && (self.y - other.y).abs() < 1.0
            && (self.w - other.w).abs() < 1.0
            && (self.h - other.h).abs() < 1.0
    }

    pub fn grown(&self, by: f32) -> CaptureRect {
        CaptureRect {
            x: self.x - by,
            y: self.y - by,
            w: (self.w + 2.0 * by).max(0.0),
            h: (self.h + 2.0 * by).max(0.0),
        }
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn in_frame(&self, pane: (f32, f32), frame: (f32, f32)) -> CaptureRect {
        if pane.0 <= 0.0 || pane.1 <= 0.0 || frame.0 <= 0.0 || frame.1 <= 0.0 {
            return *self;
        }
        let (across, down) = (frame.0 / pane.0, frame.1 / pane.1);
        CaptureRect {
            x: self.x * across,
            y: self.y * down,
            w: self.w * across,
            h: self.h * down,
        }
    }
}

pub fn frame_fits(pane: (f32, f32), picture_points: (f32, f32)) -> bool {
    (pane.0 - picture_points.0).abs() <= 1.0 && (pane.1 - picture_points.1).abs() <= 1.0
}

fn per_point(pixels: f32, points: f32) -> f32 {
    if pixels > 0.0 && points > 0.0 {
        pixels / points
    } else {
        1.0
    }
}

pub fn size_label(rect: CaptureRect, pixels: (f32, f32), points: (f32, f32)) -> String {
    format!(
        "{} \u{d7} {}",
        (rect.w * per_point(pixels.0, points.0)).round(),
        (rect.h * per_point(pixels.1, points.1)).round()
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Refreshes {
    size: Option<(f32, f32)>,
    frame: u64,
    asked: u8,
}

impl Refreshes {
    pub fn settled(&mut self) {
        *self = Refreshes::default();
    }

    pub fn asks_again(&mut self, size: (f32, f32), frame: u64) -> bool {
        match self.size {
            Some(asked) if frame_fits(size, asked) => {
                if self.frame == frame || self.asked >= MOST_REFRESHES {
                    return false;
                }
                self.frame = frame;
                self.asked += 1;
                true
            }
            _ => {
                *self = Refreshes {
                    size: Some(size),
                    frame,
                    asked: 1,
                };
                true
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapturePress {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub bounds: (f32, f32),
    pub dragging: bool,
}

impl CapturePress {
    pub fn at(from: (f32, f32), bounds: (f32, f32)) -> CapturePress {
        CapturePress {
            from,
            to: from,
            bounds,
            dragging: false,
        }
    }

    pub fn move_to(&mut self, to: (f32, f32)) {
        self.to = to;
        let (dx, dy) = (to.0 - self.from.0, to.1 - self.from.1);
        if dx.hypot(dy) >= DRAG_SLOP {
            self.dragging = true;
        }
    }

    pub fn rect(&self) -> Option<CaptureRect> {
        self.dragging
            .then(|| CaptureRect::spanning(self.from, self.to, self.bounds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_spans_its_two_corners_inside_the_page() {
        let rect = CaptureRect::spanning((300.0, 200.0), (-20.0, 50.0), (800.0, 600.0));
        assert_eq!(
            rect,
            CaptureRect {
                x: 0.0,
                y: 50.0,
                w: 300.0,
                h: 150.0
            }
        );
    }

    #[test]
    fn only_a_drag_over_thirty_points_on_both_sides_copies() {
        assert!(
            CaptureRect {
                x: 0.0,
                y: 0.0,
                w: 31.0,
                h: 31.0
            }
            .copies()
        );
        assert!(
            !CaptureRect {
                x: 0.0,
                y: 0.0,
                w: 30.0,
                h: 200.0
            }
            .copies()
        );
        assert!(
            !CaptureRect {
                x: 0.0,
                y: 0.0,
                w: 200.0,
                h: 30.0
            }
            .copies()
        );
    }

    #[test]
    fn a_press_becomes_a_drag_only_past_the_slop() {
        let mut press = CapturePress::at((100.0, 100.0), (800.0, 600.0));
        press.move_to((102.0, 102.0));
        assert_eq!(press.rect(), None);
        press.move_to((300.0, 200.0));
        assert_eq!(
            press.rect(),
            Some(CaptureRect {
                x: 100.0,
                y: 100.0,
                w: 200.0,
                h: 100.0
            })
        );
        press.move_to((101.0, 101.0));
        assert!(press.rect().is_some());
    }

    #[test]
    fn the_size_reads_in_pixels_of_the_frame() {
        let rect = CaptureRect {
            x: 10.0,
            y: 10.0,
            w: 200.0,
            h: 100.5,
        };
        assert_eq!(
            size_label(rect, (1600.0, 1200.0), (800.0, 600.0)),
            "400 \u{d7} 201"
        );
        assert_eq!(
            size_label(rect, (0.0, 0.0), (800.0, 600.0)),
            "200 \u{d7} 101"
        );
        assert_eq!(
            size_label(rect, (1600.0, 1500.0), (800.0, 600.0)),
            "400 \u{d7} 251"
        );
    }

    #[test]
    fn an_area_over_a_stretched_frame_maps_into_that_frame() {
        let rect = CaptureRect {
            x: 900.0,
            y: 60.0,
            w: 80.0,
            h: 40.0,
        };
        assert_eq!(
            rect.in_frame((1000.0, 600.0), (800.0, 600.0)),
            CaptureRect {
                x: 720.0,
                y: 60.0,
                w: 64.0,
                h: 40.0
            }
        );
        assert_eq!(rect.in_frame((800.0, 600.0), (800.0, 600.0)), rect);
        assert_eq!(rect.in_frame((1000.0, 600.0), (0.0, 0.0)), rect);
    }

    #[test]
    fn a_stale_frame_asks_again_for_each_new_frame_up_to_a_limit() {
        let mut refreshes = Refreshes::default();
        assert!(refreshes.asks_again((1000.0, 600.0), 1));
        assert!(!refreshes.asks_again((1000.0, 600.0), 1));
        assert!(refreshes.asks_again((1000.0, 600.0), 2));
        assert!(refreshes.asks_again((1000.0, 600.0), 3));
        assert!(!refreshes.asks_again((1000.0, 600.0), 4));
        assert!(refreshes.asks_again((900.0, 600.0), 4));
        refreshes.settled();
        assert!(refreshes.asks_again((900.0, 600.0), 4));
    }

    #[test]
    fn a_frame_fits_a_pane_within_a_point() {
        assert!(frame_fits((800.0, 600.0), (800.5, 599.2)));
        assert!(!frame_fits((800.0, 600.0), (800.0, 640.0)));
    }

    #[test]
    fn a_rect_holds_its_top_left_edge_but_not_its_far_edge() {
        let rect = CaptureRect {
            x: 10.0,
            y: 20.0,
            w: 100.0,
            h: 50.0,
        };
        assert!(rect.contains((10.0, 20.0)));
        assert!(rect.contains((109.5, 69.5)));
        assert!(!rect.contains((110.0, 40.0)));
        assert!(!rect.contains((50.0, 19.0)));
        assert!(rect.matches(&CaptureRect { x: 10.5, ..rect }));
        assert!(!rect.matches(&CaptureRect { w: 102.0, ..rect }));
        assert_eq!(
            rect.grown(6.0),
            CaptureRect {
                x: 4.0,
                y: 14.0,
                w: 112.0,
                h: 62.0
            }
        );
    }
}
