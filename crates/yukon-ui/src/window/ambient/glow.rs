use std::time::{Duration, Instant};
use yukon_theme::RgbaColor;

use crate::primitives::tokens::duration;

pub(super) type Palette = [RgbaColor; 3];

const FADE: Duration = duration::SCENE;
const FRAME_TICK: Duration = Duration::from_millis(32);
const VIDEO_TICK: Duration = Duration::from_millis(1250);
const PAGE_TICK: Duration = Duration::from_secs(5);
const RETRY_TICK: Duration = Duration::from_secs(2);
const BACKOFF_TICK: Duration = Duration::from_secs(15);

pub(super) struct Glow {
    pub pending: bool,
    from: Palette,
    to: Palette,
    start: Option<Instant>,
    next: Option<Instant>,
    frozen: bool,
    failures: u8,
}

impl Glow {
    pub fn new(fallback: Palette) -> Self {
        Self {
            pending: false,
            from: fallback,
            to: fallback,
            start: None,
            next: None,
            frozen: false,
            failures: 0,
        }
    }

    pub fn ready(&self, now: Instant) -> bool {
        !self.pending && !self.frozen && self.next.is_none_or(|next| next <= now)
    }

    pub fn accept(
        &mut self,
        sample: Option<([u32; 3], bool)>,
        fallback: Palette,
        reduced: bool,
        now: Instant,
    ) {
        self.failures = if sample.is_none() {
            self.failures.saturating_add(1)
        } else {
            0
        };
        self.frozen = reduced && (sample.is_some() || self.failures >= 3);
        let (colors, video) = sample
            .map(|(rgb, video)| (rgb.map(RgbaColor::hex), video))
            .unwrap_or((fallback, false));
        let interval = match self.failures {
            0 if video => VIDEO_TICK,
            1 => RETRY_TICK,
            0 | 2 => PAGE_TICK,
            _ => BACKOFF_TICK,
        };
        self.next = Some(now + interval);
        if self.to.iter().zip(colors).any(|(a, b)| {
            (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() + (a.a - b.a).abs() > 0.045
        }) {
            self.from = self.colors(now);
            self.to = colors;
            self.start = (!reduced).then_some(now);
        }
    }

    pub fn colors(&self, now: Instant) -> Palette {
        let Some(start) = self.start else {
            return self.to;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= FADE {
            return self.to;
        }
        let t = elapsed.as_secs_f32() / FADE.as_secs_f32();
        std::array::from_fn(|i| self.from[i].mix_oklab(self.to[i], t * t * (3.0 - 2.0 * t)))
    }

    pub fn wake(&self, now: Instant) -> Option<Duration> {
        if self
            .start
            .is_some_and(|start| now.saturating_duration_since(start) < FADE)
        {
            return Some(FRAME_TICK);
        }
        self.next
            .filter(|next| !self.frozen && !self.pending && *next > now)
            .map(|next| next.saturating_duration_since(now))
    }
}

pub(super) fn tint(color: RgbaColor, dark: bool) -> RgbaColor {
    let mut hsl = color.to_hsl();
    hsl.l = hsl.l.clamp(0.35, 0.61);
    hsl.s = (hsl.s * 1.14).min(1.0);
    let alpha = if dark { 0.38 } else { 0.23 };
    RgbaColor::from_hsl(hsl, alpha * color.a * (0.32 + 0.68 * hsl.s))
}
