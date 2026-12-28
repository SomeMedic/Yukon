use super::{CURRENT, Chrome, CommandPanel, Drive, Frame, Pose, Spec, lerp, view};
use crate::primitives::tokens::duration;

pub(super) const THEMED: Spec = Spec {
    open: Drive::over(duration::MEDIUM),
    close: Drive::over(duration::BASE),
    shrunk: 0.96,
    fades: true,
    ..CURRENT
};

pub(super) fn panel(c: &Chrome, shown_panel: &CommandPanel, shown: f32) -> Pose {
    let rect = view::themes::geometry(c, shown_panel).rect;
    themed_pose(
        c.p.browser_theme,
        Frame {
            left: rect.x,
            top: rect.y,
            width: rect.w,
        },
        view::themes::radius(c, false),
        shown,
    )
}

fn themed_pose(theme: yukon_theme::BrowserTheme, frame: Frame, radius: f32, shown: f32) -> Pose {
    use yukon_theme::BrowserTheme::{Canoe, Carbon, Lagoon};

    let from = match theme {
        Lagoon => THEMED.shrunk,
        Carbon => 0.975,
        Canoe => 0.95,
    };
    Pose {
        opacity: shown,
        radius,
        scale: lerp(from, 1., shown),
        dx: 0.,
        dy: 0.,
        clip: None,
        frame,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Follow, span_of};
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn theme_search_settles_in_place_and_reverses_without_a_jump() {
        use yukon_theme::BrowserTheme;

        let frame = Frame {
            left: 64.,
            top: 120.,
            width: 640.,
        };
        let start = Instant::now();
        let turn = start + Duration::from_millis(48);
        let mut amount = Follow::at(0., start);
        amount.go(1., THEMED.open, span_of(THEMED.open, 1.), start);
        let shown = amount.value(turn);
        assert!(shown > 0. && shown < 1.);
        let end = turn + span_of(THEMED.close, shown);
        amount.go(0., THEMED.close, span_of(THEMED.close, shown), turn);
        assert!(!amount.moving(end + Duration::from_millis(1)));
        for theme in BrowserTheme::ALL {
            let incoming = themed_pose(theme, frame, 16., shown);
            assert_eq!(incoming, themed_pose(theme, frame, 16., amount.value(turn)));
            assert_eq!((incoming.dx, incoming.dy), (0., 0.));
            assert!(incoming.scale > 0.95 && incoming.scale < 1.);
            let rest = themed_pose(theme, frame, 16., 1.);
            assert_eq!((rest.dy, rest.scale, rest.opacity), (0., 1., 1.));
            assert_eq!(rest.frame, frame);
        }
    }
}
