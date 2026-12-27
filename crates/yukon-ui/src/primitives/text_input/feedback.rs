use std::time::Instant;

use gpui::{Bounds, Hsla, PaintQuad, Window, fill, point, size};
use yukon_theme::motion::duration;

use crate::scale::px;
use crate::sidebar::motion_clock;

#[derive(Clone, Copy, Default)]
pub(super) struct FieldFeedback {
    focused: bool,
    pulse: Option<(Instant, bool)>,
}

impl FieldFeedback {
    pub(super) fn focus(&mut self, active: bool, now: Instant) {
        if active != self.focused {
            self.focused = active;
            self.pulse = active.then_some((now, true));
        }
    }

    pub(super) fn edit(&mut self, now: Instant) {
        if self.focused {
            self.pulse = Some((now, false));
        }
    }

    fn glow(self, now: Instant) -> Option<(f32, f32)> {
        let (start, focus) = self.pulse?;
        let length = if focus {
            duration::BASE
        } else {
            duration::FAST
        };
        let t = now.saturating_duration_since(start).as_secs_f32() / length.as_secs_f32();
        if t >= 1. {
            return None;
        }
        let strength = (1. - t).powi(2);
        let radius = if focus { 4. } else { 2.5 };
        Some((radius * (1. - 0.6 * strength), strength * 0.19))
    }

    pub(super) fn paint(&self, caret: &PaintQuad, color: Hsla, window: &mut Window) {
        if motion_clock::still() || !window.is_visible() {
            return;
        }
        let Some((spread, opacity)) = self.glow(motion_clock::now()) else {
            return;
        };
        let b = caret.bounds;
        let bounds = Bounds::new(
            point(b.left() - px(spread), b.top()),
            size(b.size.width + px(spread * 2.), b.size.height),
        );
        window.paint_quad(fill(bounds, color.opacity(opacity)).corner_radii(px(spread)));
        window.request_animation_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_and_typing_share_one_short_pulse_without_rescheduling_idle_frames() {
        let now = Instant::now();
        let mut field = FieldFeedback::default();
        field.edit(now);
        assert_eq!(field.glow(now), None);
        field.focus(true, now);
        let start = field.glow(now).unwrap();
        let middle = now + duration::MICRO;
        field.focus(true, middle);
        let faded = field.glow(middle).unwrap();
        assert!(faded.0 > start.0 && faded.1 < start.1);
        field.edit(middle);
        let edit = field.glow(middle).unwrap();
        assert!(edit.0 < start.0 && edit.1 > faded.1);
        assert_eq!(field.glow(middle + duration::FAST), None);
        field.edit(middle + duration::FAST);
        field.focus(false, middle + duration::FAST);
        assert_eq!(field.glow(middle + duration::FAST), None);
    }
}
