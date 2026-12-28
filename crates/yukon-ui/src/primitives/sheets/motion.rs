use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crate::primitives::tokens::{Curve, Tween, duration};
use crate::scale::px;
use crate::sidebar::motion_clock;
use gpui::{
    AnyElement, App, Bounds, ElementId, EntityId, Hsla, IntoElement, Pixels, Styled, Window,
    canvas, fill,
};

#[derive(Clone, Copy)]
pub(crate) struct Entrance {
    key: EntityId,
    pub shown: f32,
}

pub(crate) fn enter(id: ElementId, window: &mut Window, cx: &mut App) -> Entrance {
    let state = window.use_keyed_state(id, cx, |_, _| Tween::at(0.));
    let now = motion_clock::now();
    let still = cx.reduce_motion() || motion_clock::still();
    let (shown, running) = state.update(cx, |track, _| {
        if still {
            track.jump(1.);
        } else {
            track.retarget(1., duration::MEDIUM, Curve::Enter, now);
        }
        (track.value(now), track.running(now))
    });
    if running {
        window.request_animation_frame();
    }
    Entrance {
        key: state.entity_id(),
        shown,
    }
}

#[derive(Clone, Copy)]
struct Plate {
    bounds: Bounds<Pixels>,
    corner: f32,
    color: Hsla,
    scrim: Option<Hsla>,
}

struct Trail {
    plate: Plate,
    seen: bool,
    opacity: Tween,
}

#[derive(Default)]
struct Stage {
    trails: HashMap<EntityId, Trail>,
}

impl Stage {
    fn note(&mut self, entry: Entrance, plate: Plate) {
        self.trails.insert(
            entry.key,
            Trail {
                plate,
                seen: true,
                opacity: Tween::at(entry.shown),
            },
        );
    }

    fn finish(&mut self, now: Instant, still: bool, mut draw: impl FnMut(Plate, f32)) -> bool {
        if still {
            self.trails.clear();
            return false;
        }
        let modal = self
            .trails
            .values()
            .any(|track| track.seen && track.plate.scrim.is_some());
        let mut moving = false;
        self.trails.retain(|_, track| {
            if std::mem::take(&mut track.seen) {
                return true;
            }
            if modal {
                return false;
            }
            if track.opacity.to > 0.0 {
                let span = duration::fast().mul_f32(track.opacity.to);
                track.opacity.retarget(0., span, Curve::Exit, now);
            }
            if !track.opacity.running(now) {
                return false;
            }
            draw(track.plate, track.opacity.value(now));
            moving = true;
            true
        });
        moving
    }
}

type SharedStage = Rc<RefCell<Stage>>;

#[derive(Default)]
struct Stages(HashMap<gpui::WindowId, SharedStage>);

impl gpui::Global for Stages {}

impl Entrance {
    pub(crate) fn note(
        self,
        bounds: Bounds<Pixels>,
        corner: f32,
        color: Hsla,
        scrim: Option<Hsla>,
        window: &Window,
        cx: &App,
    ) {
        if cx.reduce_motion() || motion_clock::still() {
            return;
        }
        let Some(stage) = cx
            .try_global::<Stages>()
            .and_then(|all| all.0.get(&window.window_handle().window_id()))
        else {
            return;
        };
        stage.borrow_mut().note(
            self,
            Plate {
                bounds,
                corner,
                color,
                scrim,
            },
        );
    }
}

pub(crate) fn exits(window: &mut Window, cx: &mut App) -> AnyElement {
    let id = window.window_handle().window_id();
    let owner = window.use_keyed_state("overlay-exit-stage", cx, |_, cx| {
        let stage = SharedStage::default();
        cx.default_global::<Stages>().0.insert(id, stage.clone());
        cx.on_release(move |old: &mut SharedStage, cx| {
            let Some(stages) = cx.try_global::<Stages>() else {
                return;
            };
            if stages
                .0
                .get(&id)
                .is_some_and(|active| Rc::ptr_eq(active, old))
            {
                cx.global_mut::<Stages>().0.remove(&id);
            }
        })
        .detach();
        stage
    });
    let stage = owner.read(cx).clone();
    canvas(
        |_, _, _| (),
        move |_, _, window, cx| {
            let viewport = Bounds::new(Default::default(), window.viewport_size());
            let moving = stage.borrow_mut().finish(
                motion_clock::now(),
                cx.reduce_motion() || motion_clock::still(),
                |plate, shown| {
                    if let Some(scrim) = plate.scrim {
                        window.paint_quad(fill(viewport, scrim.opacity(shown)));
                    }
                    let scale = super::dialog_scale(shown);
                    let size = gpui::size(
                        plate.bounds.size.width * scale,
                        plate.bounds.size.height * scale,
                    );
                    let origin = gpui::point(
                        plate.bounds.center().x - size.width * 0.5,
                        plate.bounds.center().y - size.height * 0.5,
                    );
                    window.paint_quad(
                        fill(Bounds::new(origin, size), plate.color.opacity(0.42 * shown))
                            .corner_radii(px(plate.corner * scale)),
                    );
                },
            );
            if moving {
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

pub(crate) struct Panel {
    color: Hsla,
    entrance: Option<Entrance>,
}

impl Panel {
    pub(crate) fn new(color: Hsla) -> Self {
        Self {
            color,
            entrance: None,
        }
    }

    pub(crate) fn apply(
        &mut self,
        style: &mut gpui::StyleRefinement,
        window: &mut Window,
        cx: &mut App,
    ) {
        if style.scale.is_some() || style.opacity.is_some() {
            return;
        }
        let entry = enter("panel-entrance".into(), window, cx);
        if entry.shown < 1.0 {
            let scale = 0.99;
            style.scale = Some(scale + (1. - scale) * entry.shown);
            style.opacity = Some(entry.shown);
            style.opacity_group = Some(true);
        }
        self.entrance = Some(entry);
    }

    pub(crate) fn note(&self, bounds: Bounds<Pixels>, corner: f32, window: &Window, cx: &App) {
        if let Some(entrance) = self.entrance {
            entrance.note(bounds, corner, self.color, None, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(id: u64, shown: f32, modal: bool) -> (Entrance, Plate) {
        let entry = Entrance {
            key: id.into(),
            shown,
        };
        let plate = Plate {
            bounds: Bounds::new(Default::default(), gpui::size(px(120.), px(80.))),
            corner: 14.,
            color: gpui::black(),
            scrim: modal.then(|| gpui::black().opacity(0.2)),
        };
        (entry, plate)
    }

    #[test]
    fn closed_panels_leave_only_a_fading_plate_for_one_exit() {
        let mut stage = Stage::default();
        let now = Instant::now();
        let (entry, plate) = frame(1, 1., false);
        stage.note(entry, plate);
        assert!(!stage.finish(now, false, |_, _| panic!()));
        assert!(stage.finish(now, false, |_, shown| assert_eq!(shown, 1.)));
        assert!(stage.finish(now + duration::fast() / 2, false, |_, shown| {
            assert!(shown > 0. && shown < 1.);
        }));
        assert!(!stage.finish(now + duration::fast(), false, |_, _| panic!()));
        assert!(stage.trails.is_empty());
    }

    #[test]
    fn interrupted_entry_reverses_from_visible_opacity_and_cancels_on_reopen() {
        let mut stage = Stage::default();
        let now = Instant::now();
        let (entry, plate) = frame(1, 0.35, true);
        stage.note(entry, plate);
        stage.finish(now, false, |_, _| panic!());
        assert!(stage.finish(now, false, |_, shown| assert_eq!(shown, 0.35)));
        stage.note(entry, plate);
        assert!(!stage.finish(now, false, |_, _| panic!()));
        assert_eq!(stage.trails.len(), 1);
    }

    #[test]
    fn replacement_modal_and_reduce_motion_discard_outgoing_geometry() {
        let mut stage = Stage::default();
        let now = Instant::now();
        let (first, menu) = frame(1, 1., false);
        let (next, modal) = frame(2, 1., true);
        stage.note(first, menu);
        stage.finish(now, false, |_, _| panic!());
        stage.note(next, modal);
        assert!(!stage.finish(now, false, |_, _| panic!()));
        assert_eq!(stage.trails.len(), 1);
        assert!(stage.trails.contains_key(&next.key));
        assert!(!stage.finish(now, true, |_, _| panic!()));
        assert!(stage.trails.is_empty());
    }
}
