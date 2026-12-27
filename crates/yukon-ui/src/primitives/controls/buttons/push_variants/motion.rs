use super::*;
use crate::primitives::hover_fill::bounds_probe;

enum Paint {
    Wash,
    Plate(Hsla),
    Label(Hsla),
}

#[derive(IntoElement)]
struct Feedback {
    target: Stateful<Div>,
    paint: Paint,
    hover: Hsla,
    pressed: Hsla,
}

impl RenderOnce for Feedback {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(id) = gpui::Element::id(&self.target) else {
            return self.target;
        };
        let state = press_state(&id, window, cx);
        let shown = resolve_interaction(
            &state,
            Some(CONTROL_PRESS_SCALE),
            |over, down| over || down,
            !window.is_visible(),
            window,
            cx,
        );
        let button = track_press(self.target, &state).child(bounds_probe(&state));
        let active = |base| {
            if shown.pressed {
                self.pressed
            } else {
                forms::tint(base, self.hover, shown.fill)
            }
        };
        let colored = match self.paint {
            Paint::Wash if shown.pressed => button.bg(self.pressed),
            Paint::Wash if shown.fill > 0. => button.bg(self.hover.opacity(shown.fill)),
            Paint::Wash => button,
            Paint::Plate(base) => button.bg(active(base)),
            Paint::Label(base) => button.text_color(active(base)),
        };
        press_scaled(colored, shown.scale)
    }
}

impl PushButton {
    pub(crate) fn row_feedback(target: Stateful<Div>, p: &Palette) -> AnyElement {
        Feedback {
            target,
            paint: Paint::Wash,
            hover: p.row_hover,
            pressed: p.popover_row_pressed,
        }
        .into_any_element()
    }

    pub(crate) fn plate_feedback(
        target: Stateful<Div>,
        base: Hsla,
        hover: Hsla,
        pressed: Hsla,
        outline: Option<Hsla>,
    ) -> AnyElement {
        Feedback {
            target: target.when_some(outline, |plate, color| plate.border_1().border_color(color)),
            paint: Paint::Plate(base),
            hover,
            pressed,
        }
        .into_any_element()
    }

    pub(crate) fn label_feedback(target: Stateful<Div>, base: Hsla, hover: Hsla) -> AnyElement {
        Feedback {
            target,
            paint: Paint::Label(base),
            hover,
            pressed: hover.opacity(opacity::STRONG),
        }
        .into_any_element()
    }
}
