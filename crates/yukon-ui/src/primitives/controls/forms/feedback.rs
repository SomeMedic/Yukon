use super::*;
use crate::primitives::theme_bridge::{hsla, theme_color};

fn follow(track: &mut Tween, target: f32, animate: bool, now: Instant) -> f32 {
    if animate && track.value(now) != target {
        track.retarget(target, duration::fast(), Curve::Enter, now);
    } else {
        track.jump(target);
    }
    track.value(now)
}

pub(in crate::primitives::controls) fn pressing(
    element: gpui::Stateful<gpui::Div>,
    key: ElementId,
    scale: Option<f32>,
    hover: bool,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Stateful<gpui::Div>, Interaction) {
    let state = press_state(&key, window, cx);
    let shown = resolve_interaction(
        &state,
        scale,
        |over, down| hover && (over || down),
        !hover,
        window,
        cx,
    );
    (track_press(element, &state), shown)
}

pub(in crate::primitives::controls) fn tint(rest: Hsla, active: Hsla, amount: f32) -> Hsla {
    if amount <= 0. {
        rest
    } else if amount >= 1. {
        active
    } else {
        hsla(theme_color(rest).mix(theme_color(active), amount))
    }
}

pub(super) fn slider_position(
    id: &ElementId,
    value: f32,
    focused: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let key = press_key(id, "thumb");
    let state = window.use_keyed_state(key, cx, |_, _| Tween::at(value));
    let animate =
        focused && window.last_input_was_keyboard() && !cx.has_active_drag() && !cx.reduce_motion();
    let now = motion_clock::now();
    let position = state.update(cx, |track, _| follow(track, value, animate, now));
    if state.read(cx).running(now) {
        window.request_animation_frame();
    }
    position
}

pub fn mark(mark: Mark, glyph: f32, side: f32, color: Hsla) -> impl IntoElement {
    stroke(mark_points(mark, glyph), glyph, side, color)
}

type Points = SmallVec<[(f32, f32); 3]>;

fn stroke(points: Points, glyph: f32, side: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let options = gpui::StrokeOptions {
                line_width: glyph * MARK_STROKE_PER_POINT * crate::scale::current(),
                line_cap: gpui::LineCap::Round,
                line_join: gpui::LineJoin::Round,
                ..Default::default()
            };
            let mut builder =
                gpui::PathBuilder::stroke(px(0.)).with_style(gpui::PathStyle::Stroke(options));
            for (index, (x, y)) in points.into_iter().enumerate() {
                let at = gpui::point(center.x + px(x), center.y + px(y));
                if index == 0 {
                    builder.move_to(at);
                } else {
                    builder.line_to(at);
                }
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(side))
}

#[derive(Clone, Copy)]
struct CheckMotion {
    coverage: Tween,
    shape: Tween,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CheckFrame {
    coverage: f32,
    shape: f32,
    moving: bool,
}

impl CheckMotion {
    fn new(mark: Option<Mark>) -> Self {
        Self {
            coverage: Tween::at(if mark.is_some() { 1. } else { 0. }),
            shape: Tween::at(if mark == Some(Mark::Check) { 1. } else { 0. }),
        }
    }

    fn frame(&mut self, mark: Option<Mark>, still: bool, now: Instant) -> CheckFrame {
        if let Some(mark) = mark {
            let animate = !still && self.coverage.value(now) > 0.;
            follow(
                &mut self.shape,
                if mark == Mark::Check { 1. } else { 0. },
                animate,
                now,
            );
        } else if still {
            self.shape.jump(self.shape.to);
        }
        let coverage = follow(
            &mut self.coverage,
            if mark.is_some() { 1. } else { 0. },
            !still,
            now,
        );
        CheckFrame {
            coverage,
            shape: self.shape.value(now),
            moving: self.coverage.running(now) || self.shape.running(now),
        }
    }
}

fn visible_stroke(frame: CheckFrame) -> Points {
    let mut points = mark_points(Mark::Check, CHECK_GLYPH);
    if frame.shape < 1. {
        let dash = mark_points(Mark::Dash, CHECK_GLYPH);
        for ((x, y), (start_x, start_y)) in points.iter_mut().zip([dash[0], (0., 0.), dash[1]]) {
            *x = start_x + (*x - start_x) * frame.shape;
            *y = start_y + (*y - start_y) * frame.shape;
        }
    }
    if frame.coverage >= 1. {
        return points;
    }
    let len = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
    let first = len(points[0], points[1]);
    let second = len(points[1], points[2]);
    let distance = (first + second) * frame.coverage;
    let (end, fraction) = if distance <= first {
        (1, distance / first)
    } else {
        (2, (distance - first) / second)
    };
    let (x, y) = points[end - 1];
    let (to_x, to_y) = points[end];
    points[end] = (x + (to_x - x) * fraction, y + (to_y - y) * fraction);
    points.truncate(end + 1);
    points
}

pub(super) fn check_face(
    id: &ElementId,
    mark: Option<Mark>,
    hover: f32,
    p: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let key = press_key(id, "check-mark");
    let state = window.use_keyed_state(key, cx, |_, _| CheckMotion::new(mark));
    let still = cx.reduce_motion();
    let frame = state.update(cx, |motion, _| {
        motion.frame(mark, still, motion_clock::now())
    });
    if frame.moving {
        window.request_animation_frame();
    }
    let corner = badge_corner(CHECK_BOX);
    div()
        .relative()
        .flex_none()
        .size(px(CHECK_BOX))
        .rounded(px(corner))
        .bg(tint(p.control, p.form_accent, frame.coverage))
        .when(frame.coverage < 1., |face| {
            let border = tint(p.control_border, p.form_accent, hover);
            face.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(corner))
                    .border(px(THICK_HAIRLINE))
                    .border_color(border.opacity(1. - frame.coverage)),
            )
        })
        .when(frame.coverage > 0., |face| {
            face.child(stroke(
                visible_stroke(frame),
                CHECK_GLYPH,
                CHECK_BOX,
                p.on_accent.opacity(frame.coverage),
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKS: [Option<Mark>; 3] = [None, Some(Mark::Dash), Some(Mark::Check)];

    #[test]
    fn all_checkbox_changes_settle_once_and_cancel_for_reduced_motion() {
        let start = Instant::now();
        let mid = start + duration::fast() / 2;
        let end = start + duration::fast();
        for initial in MARKS {
            for target in MARKS {
                let mut motion = CheckMotion::new(initial);
                let first = motion.frame(initial, false, start);
                assert!(!first.moving);
                let begin = motion.frame(target, false, start);
                assert_eq!(begin.coverage, first.coverage);
                assert_eq!(begin.moving, initial != target);
                let middle = motion.frame(target, false, mid);
                assert_eq!(middle.moving, initial != target);
                if initial.is_some() != target.is_some() {
                    assert!(middle.coverage > 0. && middle.coverage < 1.);
                } else if initial != target {
                    assert!(middle.shape > 0. && middle.shape < 1.);
                    assert_eq!(middle.coverage, 1.);
                }
                let mut reduced = motion;
                let quiet = reduced.frame(target, true, mid);
                assert!(!quiet.moving);
                assert_eq!(quiet, reduced.frame(target, false, mid));
                let landed = motion.frame(target, false, end);
                assert_eq!(quiet, landed);
                assert_eq!(landed.coverage > 0., target.is_some());
                assert_eq!(landed, motion.frame(target, false, end + duration::fast()));
            }
        }
    }

    #[test]
    fn check_reversals_retain_the_visible_part_of_the_stroke() {
        let start = Instant::now();
        for first in MARKS {
            for second in MARKS {
                for third in MARKS {
                    let mut motion = CheckMotion::new(first);
                    motion.frame(second, false, start);
                    let mid = start + duration::fast() / 3;
                    let previous = motion.frame(second, false, mid);
                    let next = motion.frame(third, false, mid);
                    assert_eq!(previous.coverage, next.coverage);
                    if previous.coverage > 0. {
                        assert_eq!(visible_stroke(previous), visible_stroke(next));
                    }
                    let end = motion.frame(third, false, mid + duration::fast());
                    assert!(!end.moving);
                }
            }
        }
    }

    #[test]
    fn check_and_mixed_marks_draw_at_constant_path_speed() {
        for shape in [0., 0.25, 0.5, 0.75, 1.] {
            let stroke = |coverage| {
                visible_stroke(CheckFrame {
                    coverage,
                    shape,
                    moving: true,
                })
            };
            let length = |points: Points| {
                points
                    .windows(2)
                    .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
                    .sum::<f32>()
            };
            let full = length(stroke(1.));
            for step in 1..=20 {
                let amount = step as f32 / 20.;
                let distance = length(stroke(amount));
                assert!((distance - full * amount).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn slider_keyboard_motion_retargets_continuously_and_pointer_takes_over_immediately() {
        let start = Instant::now();
        let mut track = Tween::at(0.25);
        assert_eq!(follow(&mut track, 0.25, true, start), 0.25);
        assert!(!track.running(start));
        assert_eq!(follow(&mut track, 0.75, true, start), 0.25);
        let mid = start + duration::fast() / 2;
        let value = follow(&mut track, 0.75, true, mid);
        assert!(value > 0.25 && value < 0.75);
        assert_eq!(follow(&mut track, 0., true, mid), value);
        assert_eq!(follow(&mut track, 0.5, false, mid), 0.5);
        assert!(!track.running(mid));
        assert_eq!(follow(&mut track, 0.5, true, mid), 0.5);
        assert!(!track.running(mid));
    }

    #[test]
    fn reduced_motion_finishes_a_switch_without_losing_its_pending_value() {
        let start = Instant::now();
        let mut motion = ToggleMotion::new(false);
        assert!(motion.press(start, false));
        assert_eq!(motion.frame(start, true), (1., false));
        motion.sync(false, start + duration::fast(), false);
        assert_eq!(motion.frame(start + duration::fast(), false), (1., false));
        motion.sync(false, start + USER_CHANGE_WINDOW, false);
        assert_eq!(motion.frame(start + USER_CHANGE_WINDOW, true), (0., false));
    }
}
