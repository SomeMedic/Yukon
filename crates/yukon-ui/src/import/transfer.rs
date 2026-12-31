use super::*;
use crate::look::Palette;
use crate::primitives::ambient;
use crate::primitives::controls::{progress_bar, progress_ring};
use crate::primitives::tokens::{Curve, Tween, border};
use gpui::{AnyElement, Hsla, ObjectFit, img, linear_color_stop, linear_gradient, relative};
use yukon_theme::motion::{duration, ease};
use yukon_theme::tokens::{opacity, radius};

const CATEGORY_ROW: f32 = 40.;

pub(super) fn failed(progress: &ImportProgress) -> bool {
    progress.error.is_some()
        || progress
            .stages
            .iter()
            .any(|stage| matches!(stage.state, StageState::Failed(_)))
}

fn fraction(stage: &ImportStage) -> f32 {
    match stage.state {
        StageState::Done => 1.,
        StageState::Waiting => 0.,
        StageState::Running if stage.source_checked => 0.5 + 0.5 * stage.fraction().unwrap_or(0.),
        StageState::Running => stage.fraction().unwrap_or(0.),
        StageState::Failed(_) if stage.source_checked => 0.5,
        StageState::Failed(_) => 0.,
    }
}

fn target(progress: Option<&ImportProgress>) -> f32 {
    let Some(progress) = progress else { return 0. };
    if progress.succeeded()
        && !failed(progress)
        && progress.stages.iter().all(|s| s.state == StageState::Done)
    {
        return 1.;
    }
    let completed = 2. * progress.stages.iter().map(fraction).sum::<f32>();
    completed / (2 * progress.stages.len() + 1) as f32
}

pub(super) struct Motion {
    meter: Tween,
    marks: Vec<Tween>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            meter: Tween::at(0.),
            marks: Vec::new(),
        }
    }
}

impl Motion {
    pub(super) fn tick(
        &mut self,
        progress: Option<&ImportProgress>,
        now: Instant,
        still: bool,
    ) -> bool {
        let goal = target(progress);
        if still || goal < self.meter.to {
            self.meter.jump(goal);
        } else {
            self.meter.retarget(goal, duration::LONG, Curve::Move, now);
        }
        let stages = progress.map_or(&[][..], |p| p.stages.as_slice());
        self.marks.resize(stages.len(), Tween::at(0.));
        for (index, (mark, stage)) in self.marks.iter_mut().zip(stages).enumerate() {
            let settled = matches!(stage.state, StageState::Done | StageState::Failed(_));
            if still || !settled {
                mark.jump(if settled { 1. } else { 0. });
            } else if mark.to == 0. {
                let delay = duration::SLOW * index as u32 / stages.len() as u32;
                mark.retarget(1., duration::MEDIUM, Curve::Enter, now + delay);
            }
        }
        self.meter.running(now) || self.marks.iter().any(|mark| mark.running(now))
    }
}

fn route(color: Hsla, origin: Option<Instant>) -> impl IntoElement {
    let style = gpui::StyleRefinement::default()
        .flex_none()
        .w(px(64.))
        .h(px(space::L));
    ambient::isolated(
        "transfer-stream",
        style,
        (color, origin),
        |&(color, start), window, cx| {
            let phase = start
                .filter(|_| window.is_visible() && !cx.reduce_motion() && !motion_clock::still())
                .map(|at| {
                    ambient::phase(
                        ambient::looping("transfer-stream", Some(at), window, cx),
                        duration::SCENE + duration::LONGER,
                    )
                });
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_between()
                .children((0..6).map(|index| {
                    let amount = phase.map_or(0.45, |t| {
                        let peak = index as f32 * 0.12 + 0.2;
                        ease::smoothstep(1. - (peak - t).abs() / 0.2)
                    });
                    div()
                        .size(px(space::XS + amount * space::XS))
                        .rounded_full()
                        .bg(color.opacity(0.3 + 0.7 * amount))
                }))
                .into_any_element()
        },
    )
}

fn banner(view: &ImportWindowView, source: &str, at: Instant, now: Instant) -> gpui::Div {
    let p = &view.look.p;
    let progress = view.progress();
    let finished = progress.is_some_and(|step| step.finished);
    let error = finished && progress.is_some_and(failed);
    let color = if error {
        p.destructive
    } else if finished {
        p.success
    } else {
        p.accent
    };
    let value = view.transfer.meter.value(now);
    let percentage = format!("{}%", (value * 100.).floor() as u32);
    let title = if !view.showing_done() {
        crate::i18n::tf("Importing from {source}", &[("source", source)])
    } else if !error {
        crate::i18n::t("You're all set").to_owned()
    } else if progress.is_some_and(|step| step.stages.iter().any(|s| s.done > 0)) {
        crate::i18n::t("Partially imported").to_owned()
    } else {
        crate::i18n::t("Import failed").to_owned()
    };
    let subtitle = crate::i18n::t(if finished {
        "Import steps"
    } else if progress.is_some_and(|step| {
        step.stages.iter().any(|s| s.source_checked)
            && step.stages.iter().all(|s| {
                s.source_checked || matches!(s.state, StageState::Done | StageState::Failed(_))
            })
    }) {
        "Saving your data"
    } else if progress.is_some_and(|step| step.stages.iter().any(|s| s.source_checked)) {
        "Reading…"
    } else if progress.is_some_and(|step| step.preparing > 1) {
        "Preparing several profiles"
    } else {
        "Preparing your profile"
    });
    let id = view.plan_source.as_deref().unwrap_or_default();
    let moving = !finished && progress.is_none_or(|s| s.quiet.is_none());
    let art = !view.look.high_contrast;
    div()
        .relative()
        .overflow_hidden()
        .rounded(px(p.browser_theme.radius()))
        .border(px(border::DIVIDER))
        .border_color(p.divider)
        .bg(p.panel)
        .mb(px(space::XL))
        .when(art, |banner| {
            banner.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(relative(0.55))
                    .h_full()
                    .child(
                        img(crate::ntp::wallpaper(p.browser_theme, p.dark))
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        90.,
                        linear_color_stop(p.panel, 0.),
                        linear_color_stop(p.panel.opacity(0.), 0.65),
                    ))),
            )
        })
        .child(
            div()
                .relative()
                .p(px(space::XXL))
                .flex()
                .flex_col()
                .gap(px(space::XL))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::L))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(space::M))
                                .child(
                                    TextRole::Display
                                        .apply(div())
                                        .debug_selector(|| "import-title".into())
                                        .truncate()
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(space::L))
                                        .child(
                                            TextRole::Hero
                                                .apply(div())
                                                .id("import-percentage")
                                                .debug_selector(|| "import-percentage".into())
                                                .a11y_raw(
                                                    Role::ProgressIndicator,
                                                    format!(
                                                        "{} {}%",
                                                        crate::i18n::t("Import steps"),
                                                        (target(progress) * 100.).floor() as u32
                                                    ),
                                                )
                                                .text_color(color)
                                                .child(percentage),
                                        )
                                        .child(
                                            TextRole::SupportingEmphasis
                                                .apply(div())
                                                .text_color(p.text_secondary)
                                                .min_w_0()
                                                .truncate()
                                                .child(if finished && !source.is_empty() {
                                                    format!("{source} → Yukon")
                                                } else {
                                                    subtitle.to_owned()
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(space::L))
                                .p(px(space::L))
                                .rounded_full()
                                .bg(p.panel.opacity(opacity::status_fill(p.dark)))
                                .child(steps::app_icon(view, id, 40.))
                                .child(route(color, moving.then_some(at)))
                                .child(
                                    img(crate::ntp::yukon_logo())
                                        .size(px(40.))
                                        .object_fit(ObjectFit::Contain),
                                ),
                        ),
                )
                .child(
                    div()
                        .rounded_full()
                        .bg(p.panel.opacity(opacity::NEAR_OPAQUE))
                        .child(
                            progress_bar(value, p.divider, color)
                                .height(space::S)
                                .fill_selector("import-meter"),
                        ),
                ),
        )
}

fn category_row(stage: &ImportStage, mark: f32, first: bool, p: &Palette) -> gpui::Div {
    let (title, glyph) = kind_look(&stage.key);
    let key = stage.key.clone();
    let (color, symbol) = match stage.state {
        StageState::Done => (p.success, Some(Icon::CheckCircleFill)),
        StageState::Failed(_) => (p.destructive, Some(Icon::WarningFill)),
        StageState::Running => (p.accent, None),
        StageState::Waiting => (p.text_secondary, None),
    };
    let status = match stage.state {
        StageState::Failed(_) => crate::i18n::t("Failed").to_owned(),
        StageState::Running if stage.source_checked && stage.total.is_none() => {
            crate::i18n::t("Waiting").to_owned()
        }
        _ => stage.summary(),
    };
    div()
        .debug_selector(move || format!("import-stage:{key}"))
        .h(px(CATEGORY_ROW))
        .when(!first, |row| {
            row.border_t(px(border::DIVIDER)).border_color(p.divider)
        })
        .flex()
        .items_center()
        .gap(px(space::L))
        .child(icon(glyph, 15., p.icon))
        .child(
            TextRole::BodyEmphasis
                .apply(div())
                .flex_1()
                .child(crate::i18n::t(title)),
        )
        .child(
            TextRole::Supporting
                .apply(div())
                .text_color(if symbol.is_some() {
                    color
                } else {
                    p.text_secondary
                })
                .child(status),
        )
        .child(
            div()
                .size(px(space::XXL))
                .flex()
                .items_center()
                .justify_center()
                .child(if let Some(symbol) = symbol {
                    div()
                        .relative()
                        .top(px((1. - mark) * space::XS))
                        .opacity(mark)
                        .child(icon(symbol, space::XL, color))
                        .into_any_element()
                } else {
                    progress_ring(space::L, fraction(stage), p.divider, color).into_any_element()
                }),
        )
}

pub(super) fn body(
    view: &ImportWindowView,
    source: &str,
    at: Instant,
    now: Instant,
    done: Option<&ImportProgress>,
) -> AnyElement {
    let p = &view.look.p;
    let panel = div().child(banner(view, source, at, now));
    if let Some(progress) = done
        && (failed(progress)
            || progress.stages.len() > 7
            || progress.extensions.is_some()
            || progress.search_engine.is_some()
            || !progress.notes.is_empty()
            || progress.addresses > 0
            || progress.imported() == 0)
    {
        return panel
            .child(done_body(view, progress, p))
            .children(continuity::details(progress, p))
            .into_any_element();
    }
    let stages = view.progress().map_or(&[][..], |s| s.stages.as_slice());
    panel
        .when(done.is_some(), |panel| {
            panel.debug_selector(|| "import-done".into())
        })
        .when(done.is_none(), |panel| {
            panel.children(quiet::notice(view, source, p))
        })
        .when(!stages.is_empty(), |panel| {
            panel.child(
                div()
                    .rounded(px(radius::panel()))
                    .border(px(border::DIVIDER))
                    .border_color(p.divider)
                    .px(px(space::XL))
                    .bg(p.group_fill)
                    .children(
                        stages.iter().zip(&view.transfer.marks).enumerate().map(
                            |(i, (stage, mark))| category_row(stage, mark.value(now), i == 0, p),
                        ),
                    ),
            )
        })
        .children(done.and_then(|progress| continuity::details(progress, p)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> ImportProgress {
        let mut progress = ImportProgress::new(
            1,
            "Vivaldi",
            vec![
                ImportStage::new("bookmarks", "Bookmarks"),
                ImportStage::new("history", "History"),
            ],
        );
        for stage in &mut progress.stages {
            stage.state = StageState::Running;
        }
        progress
    }

    #[test]
    fn transfer_counts_checks_writes_and_the_final_confirmation() {
        let mut progress = run();
        assert_eq!(target(None), 0.);
        assert_eq!(target(Some(&progress)), 0.);
        progress.stages[0].source_checked = true;
        assert_eq!(target(Some(&progress)), 0.2);
        progress.stages[0].done = 25;
        progress.stages[0].total = Some(50);
        assert_eq!(target(Some(&progress)), 0.3);
        progress.stages[0].state = StageState::Done;
        assert_eq!(target(Some(&progress)), 0.4);
        progress.stages[1].state = StageState::Done;
        assert_eq!(target(Some(&progress)), 0.8);
        progress.finished = true;
        assert_eq!(target(Some(&progress)), 1.);
    }

    #[test]
    fn transfer_never_celebrates_partial_failure_cancellation_or_an_unfinished_run() {
        let mut progress = run();
        progress.stages[0].state = StageState::Done;
        progress.stages[1].state = StageState::Failed("unavailable".into());
        progress.stages[1].done = 3;
        progress.stages[1].total = Some(3);
        progress.finished = true;
        assert!(failed(&progress));
        assert_eq!(target(Some(&progress)), 0.4);
        let mut empty = ImportProgress::new(2, "Safari", vec![]);
        assert_eq!(target(Some(&empty)), 0.);
        empty.fail("Cancelled".into());
        assert!(failed(&empty));
        assert_eq!(target(Some(&empty)), 0.);
        empty.error = None;
        assert_eq!(target(Some(&empty)), 1.);
    }

    #[test]
    fn transfer_tweens_follow_the_latest_result_and_respect_reduced_motion() {
        let mut progress = run();
        let now = motion_clock::now();
        let mut motion = Motion::default();
        progress.stages[0].state = StageState::Done;
        assert!(motion.tick(Some(&progress), now, false));
        let middle = now + duration::LONG / 2;
        let before = motion.meter.value(middle);
        assert!(before > 0. && before < 0.4);
        progress.stages[1].state = StageState::Done;
        progress.finished = true;
        assert!(motion.tick(Some(&progress), middle, false));
        assert_eq!(motion.meter.value(middle), before);
        assert!(!motion.tick(Some(&progress), middle + DONE_DELAY, false));
        assert_eq!(motion.meter.value(middle + DONE_DELAY), 1.);
        let mut still = Motion::default();
        assert!(!still.tick(Some(&progress), now, true));
        assert_eq!(still.meter.value(now), 1.);
        assert!(still.marks.iter().all(|mark| mark.value(now) == 1.));
    }
}
