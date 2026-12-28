use super::*;
use crate::window::motion::{Curve, Motion};
use yukon_theme::{BrowserTheme, tokens::opacity};

type Art = (BrowserTheme, bool);

pub(super) struct Scene {
    art: Option<Art>,
    outgoing: Option<Art>,
    dissolve: Motion,
    entrance: Motion,
    section: Motion,
    pub reveal: f32,
    pub progress: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            art: None,
            outgoing: None,
            dissolve: Motion::rest(1.),
            entrance: Motion::rest(0.),
            section: Motion::rest(0.),
            reveal: 1.,
            progress: 0.,
        }
    }
}

impl Scene {
    fn advance(&mut self, art: Art, step: f32, welcome: bool, reduce: bool, now: Instant) -> bool {
        if self.art != Some(art) {
            let reversing = self.outgoing == Some(art);
            self.outgoing = self.art.replace(art);
            if self.outgoing.is_some() {
                let start = if reversing && self.dissolve.running(now) {
                    1. - self.dissolve.value(now)
                } else {
                    1.
                };
                self.dissolve.snap(start);
                self.dissolve
                    .go(0., duration::SLOWER, Curve::EaseInOutQuad, now);
            } else {
                self.section.snap(step);
            }
        }
        if reduce {
            self.dissolve.snap(0.);
            self.section.snap(step);
            self.entrance.snap(1.);
        }
        if welcome && self.entrance.target() == 0. {
            self.entrance.go(1., duration::LONG, Curve::EaseOut, now);
        }
        if self.section.target() != step {
            self.section
                .go(step, duration::SLOW, Curve::EaseInOutQuad, now);
        }
        if !self.dissolve.running(now) {
            self.outgoing = None;
        }
        self.progress = self.section.value(now);
        self.reveal = self.entrance.value(now);
        self.outgoing.is_some() || self.section.running(now) || self.entrance.running(now)
    }
}

pub(super) fn paper(ink: &Ink) -> gpui::Background {
    let base = ink.p.browser_surface();
    let alpha = if !crate::look::glass_permitted() {
        1.
    } else if ink.actions.glass {
        0.91
    } else {
        0.97
    };
    gpui::linear_gradient(
        155.,
        gpui::linear_color_stop(
            base.blend(ink.p.form_accent.opacity(opacity::WASH))
                .opacity(alpha),
            0.,
        ),
        gpui::linear_color_stop(base.opacity(alpha), 1.),
    )
}

fn image((theme, dark): Art) -> gpui::Img {
    img(crate::ntp::wallpaper(theme, dark))
        .absolute()
        .inset_0()
        .size_full()
        .object_fit(gpui::ObjectFit::Cover)
}

impl OnboardingWindowView {
    pub(super) fn scenery(
        &mut self,
        ink: &Ink,
        window: &mut Window,
        cx: &mut Context<Self>,
        now: Instant,
    ) -> gpui::Div {
        let art = (ink.p.browser_theme, ink.dark);
        let step = self.flow.section_index(&self.context()) as f32 + 1.;
        if self.scene.advance(
            art,
            step,
            self.flow.step == Step::Welcome,
            cx.reduce_motion(),
            now,
        ) {
            window.request_animation_frame();
        }
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(image(art))
            .child(crate::ntp::wallpaper_motion(art.0, art.1, 0.))
            .when_some(self.scene.outgoing, |layer, old| {
                layer.child(image(old).opacity(self.scene.dissolve.value(now)))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_scene_settles_and_can_reverse_the_step_mid_motion() {
        let mut scene = Scene::default();
        let now = crate::sidebar::motion_clock::now();
        let lagoon = (BrowserTheme::Lagoon, true);
        let canoe = (BrowserTheme::Canoe, false);
        assert!(scene.advance(lagoon, 1., true, false, now));
        assert_eq!(scene.reveal, 0.);
        let start = now + duration::LONG;
        assert!(!scene.advance(lagoon, 1., true, false, start));
        assert_eq!(scene.reveal, 1.);
        assert!(scene.advance(canoe, 2., false, false, start));
        assert_eq!(scene.outgoing, Some(lagoon));
        let mid = start + duration::SLOW / 2;
        assert!(scene.advance(canoe, 1., true, false, mid));
        assert!((scene.progress - 1.5).abs() < 0.01);
        assert!(!scene.advance(canoe, 1., true, false, mid + duration::LONG));
        assert_eq!(scene.outgoing, None);
        assert_eq!(scene.progress, 1.);
    }

    #[test]
    fn onboarding_reduce_motion_finishes_pending_transitions() {
        let mut scene = Scene::default();
        let now = crate::sidebar::motion_clock::now();
        assert!(scene.advance((BrowserTheme::Canoe, false), 1., true, false, now));
        assert!(!scene.advance((BrowserTheme::Carbon, true), 3., false, true, now));
        assert_eq!(
            (scene.progress, scene.reveal, scene.outgoing),
            (3., 1., None)
        );
    }
}
