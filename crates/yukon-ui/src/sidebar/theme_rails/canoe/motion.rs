#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::time::Instant;

use gpui::{App, Window};
use yukon_state::TabId;

use super::Shelf;
use crate::primitives::presence::{Presence, Showing};
use crate::primitives::tokens::{Curve, Tween, duration};
use crate::sidebar::motion_clock;

fn instant(window: &Window, cx: &App) -> bool {
    motion_clock::still() || cx.reduce_motion() || !window.is_visible() || cx.has_active_drag()
}

pub(super) fn visibility(shown: bool, window: &mut Window, cx: &mut App) -> Option<Showing> {
    let memory = window.use_keyed_state("canoe-presence", cx, |_, _| {
        RefCell::new(Presence::<()>::default())
    });
    let mut presence = memory.read(cx).borrow_mut();
    let now = motion_clock::now();
    let present = presence.update(shown.then_some(&()), now, instant(window, cx))?;
    if presence.running(now) {
        window.request_animation_frame();
    }
    Some(present.showing)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub left: f32,
    pub width: f32,
    pub opacity: f32,
}

impl Slot {
    fn between(self, end: Self, t: f32) -> Self {
        Self {
            left: mix(self.left, end.left, t),
            width: mix(self.width, end.width, t),
            opacity: mix(self.opacity, end.opacity, t),
        }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

struct Layout {
    shelf: Shelf,
    active: Option<usize>,
    tabs: Vec<TabId>,
    count: usize,
}

impl Layout {
    fn fits(shelf: Shelf, count: usize) -> bool {
        let extra = count.saturating_sub(1) as f32 * (shelf.inactive + shelf.spacing);
        shelf.address + extra <= shelf.visible
    }

    fn tracked(shelf: Shelf, active: Option<usize>, tabs: &[TabId]) -> &[TabId] {
        if Self::fits(shelf, tabs.len()) {
            tabs
        } else {
            active
                .and_then(|index| tabs.get(index))
                .map_or(&[], std::slice::from_ref)
        }
    }

    fn slot(&self, index: usize) -> Slot {
        let shelf = self.shelf;
        let mut left = index as f32 * (shelf.inactive + shelf.spacing);
        if self.active.is_some_and(|active| index > active) {
            left += shelf.address - shelf.inactive;
        }
        Slot {
            left,
            width: if self.active == Some(index) {
                shelf.address
            } else {
                shelf.inactive
            },
            opacity: 1.,
        }
    }

    fn resting(&self) -> Frame {
        let shelf = self.shelf;
        Frame {
            shelf,
            reload: if shelf.reload() { shelf.controls } else { 0. },
            overview: if shelf.overview { shelf.controls } else { 0. },
            marker: self.active.map(|i| self.slot(i)),
            slots: Vec::new(),
        }
    }
}

pub(super) struct Frame {
    pub(super) shelf: Shelf,
    pub(super) reload: f32,
    pub(super) overview: f32,
    pub(super) marker: Option<Slot>,
    pub(super) slots: Vec<Slot>,
}

struct Motion {
    layout: Layout,
    start: Frame,
    progress: Tween,
}

impl Motion {
    fn new(shelf: Shelf, active: Option<usize>, tabs: &[TabId]) -> Self {
        let layout = Layout {
            shelf,
            active,
            tabs: Layout::tracked(shelf, active, tabs).to_vec(),
            count: tabs.len(),
        };
        Self {
            start: layout.resting(),
            layout,
            progress: Tween::at(1.),
        }
    }

    fn frame(&self, now: Instant) -> Frame {
        let mut end = self.layout.resting();
        if !self.progress.running(now) {
            return end;
        }
        let t = self.progress.value(now);
        let start = &self.start;
        if start.slots.is_empty() {
            if let Some(marker) = &mut end.marker {
                marker.opacity = t;
            }
            return end;
        }
        end.shelf.visible = mix(start.shelf.visible, end.shelf.visible, t);
        end.shelf.width = mix(start.shelf.width, end.shelf.width, t);
        end.shelf.left = mix(start.shelf.left, end.shelf.left, t);
        end.shelf.bottom = mix(start.shelf.bottom, end.shelf.bottom, t);
        end.reload = mix(start.reload, end.reload, t);
        end.overview = mix(start.overview, end.overview, t);
        if let (Some(from), Some(to)) = (start.marker, end.marker) {
            end.marker = Some(from.between(to, t));
        }
        end.slots = start
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| slot.between(self.layout.slot(index), t))
            .collect();
        end
    }

    fn update(
        &mut self,
        shelf: Shelf,
        active: Option<usize>,
        tabs: &[TabId],
        still: bool,
        now: Instant,
    ) {
        let old = &self.layout;
        let tracked = Layout::tracked(shelf, active, tabs);
        if old.shelf == shelf
            && old.active == active
            && old.count == tabs.len()
            && old.tabs == tracked
        {
            if still {
                self.progress.jump(1.);
            }
            return;
        }
        let resized =
            (old.shelf.width + 2. * old.shelf.left - shelf.width - 2. * shelf.left).abs() > 0.5;
        if still
            || resized
            || old.shelf.narrow != shelf.narrow
            || old.shelf.small != shelf.small
            || old.shelf.private_home() != shelf.private_home()
            || old.active.is_none()
            || active.is_none()
            || old.tabs.is_empty()
            || tabs.is_empty()
        {
            *self = Self::new(shelf, active, tabs);
            return;
        }
        if old.count != old.tabs.len() || tracked.len() != tabs.len() {
            let reveal = old.active != active || old.tabs != tracked;
            *self = Self::new(shelf, active, tabs);
            if reveal {
                self.progress.jump(0.);
                self.progress
                    .retarget(1., duration::fast(), Curve::Enter, now);
            }
            return;
        }
        let mut frame = self.frame(now);
        let mut previous_end = 0.;
        let mut previous_index = None;
        let mut slots = Vec::with_capacity(tabs.len());
        for id in tabs {
            if let Some(index) = old.tabs.iter().position(|tab| tab == id) {
                if previous_index.is_some_and(|prior| index < prior) {
                    *self = Self::new(shelf, active, tabs);
                    return;
                }
                previous_index = Some(index);
                let slot = frame
                    .slots
                    .get(index)
                    .copied()
                    .unwrap_or_else(|| old.slot(index));
                previous_end = slot.left + slot.width;
                slots.push(slot);
            } else {
                slots.push(Slot {
                    left: previous_end,
                    width: 0.,
                    opacity: 0.,
                });
            }
        }
        frame.slots = slots;
        self.start = frame;
        self.layout = Layout {
            shelf,
            active,
            tabs: tracked.to_vec(),
            count: tabs.len(),
        };
        self.progress.jump(0.);
        self.progress
            .retarget(1., duration::base(), Curve::Enter, now);
    }
}

pub(super) fn frame(
    shelf: Shelf,
    active: Option<usize>,
    tabs: &[TabId],
    window: &mut Window,
    cx: &mut App,
) -> Frame {
    let memory = window.use_keyed_state("canoe-tab-motion", cx, |_, _| {
        RefCell::new(Motion::new(shelf, active, tabs))
    });
    let now = motion_clock::now();
    let mut motion = memory.read(cx).borrow_mut();
    motion.update(shelf, active, tabs, instant(window, cx), now);
    if motion.progress.running(now) {
        window.request_animation_frame();
    }
    motion.frame(now)
}
