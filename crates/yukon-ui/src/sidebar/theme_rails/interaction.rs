use std::cell::Cell;
use std::time::Instant;

use gpui::{App, Div, ElementId, Stateful, Window, div, prelude::*};

use crate::look::Palette;
use crate::primitives::controls::press_scaled;
use crate::primitives::hover_fill::{bounds_probe, press_state, resolve_interaction, track_press};
use crate::primitives::tokens::{Curve, Tween, duration, press_scale};
use crate::scale::px;
use crate::sidebar::motion_clock;

pub(super) fn surface(
    row: Stateful<Div>,
    id: &ElementId,
    corner: f32,
    p: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let state = press_state(id, window, cx);
    let shown = resolve_interaction(
        &state,
        (!cx.has_active_drag()).then_some(press_scale::CONTROL),
        |hover, pressed| hover || pressed,
        motion_clock::still() || !window.is_visible(),
        window,
        cx,
    );
    let wash = if shown.pressed {
        p.tab_pressed
    } else {
        p.tab_hover.opacity(shown.fill)
    };
    track_press(press_scaled(row, shown.scale), &state)
        .relative()
        .child(bounds_probe(&state))
        .when(wash.a > 0., |row| {
            row.child(div().absolute().inset_0().rounded(px(corner)).bg(wash))
        })
}

#[derive(Clone, Copy)]
struct Marker {
    tabs: usize,
    position: Tween,
}

impl Marker {
    fn new(index: usize, tabs: usize) -> Self {
        Self {
            tabs,
            position: Tween::at(index as f32),
        }
    }

    fn offset(&mut self, index: usize, tabs: usize, instant: bool, now: Instant) -> f32 {
        let target = index as f32;
        if instant || self.tabs != tabs || (target - self.position.to).abs() > 3. {
            *self = Self::new(index, tabs);
        } else {
            self.position
                .retarget(target, duration::MEDIUM, Curve::Enter, now);
        }
        self.position.value(now) - target
    }
}

pub(super) fn marker(
    selected: Option<usize>,
    count: usize,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let Some(index) = selected else { return 0. };
    let state = window.use_keyed_state("carbon-tab-marker", cx, |_, _| {
        Cell::new(Marker::new(index, count))
    });
    let memory = state.read(cx);
    let mut marker = memory.get();
    let now = motion_clock::now();
    let instant =
        motion_clock::still() || cx.reduce_motion() || !window.is_visible() || cx.has_active_drag();
    let offset = marker.offset(index, count, instant, now);
    memory.set(marker);
    if marker.position.running(now) {
        window.request_animation_frame();
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_marker_retargets_from_its_current_position_and_stops() {
        let start = motion_clock::now();
        let mut marker = Marker::new(0, 5);
        assert_eq!(marker.offset(0, 5, false, start), 0.);
        assert!(!marker.position.running(start));
        assert_eq!(marker.offset(1, 5, false, start), -1.);
        let middle = start + duration::MEDIUM / 2;
        let x = marker.offset(1, 5, false, middle) + 1.;
        assert!(x > 0. && x < 1.);
        assert!((marker.offset(0, 5, false, middle) - x).abs() < 0.001);
        assert_eq!(marker.offset(0, 5, false, middle + duration::MEDIUM), 0.);
        assert!(!marker.position.running(middle + duration::MEDIUM));
        let next = middle + duration::MEDIUM;
        assert_eq!(marker.offset(3, 5, false, next), -3.);
        assert!(marker.position.running(next + duration::fast()));
    }

    #[test]
    fn rail_marker_jumps_for_distant_tabs_reduced_motion_and_changed_lists() {
        let mut marker = Marker::new(0, 5);
        let start = motion_clock::now();
        for (index, count, instant) in [(4, 5, false), (3, 5, true), (2, 4, false)] {
            assert_eq!(marker.offset(index, count, instant, start), 0.);
            assert!(!marker.position.running(start));
        }
    }
}
