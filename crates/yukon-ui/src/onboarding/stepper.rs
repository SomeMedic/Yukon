use super::*;
use crate::i18n::{t, tf};
use crate::msg::{Emit, Msg};
use crate::primitives::tokens::{space, typography::TextRole};
use crate::settings::panes::browser_theme;

impl OnboardingWindowView {
    pub(super) fn progress(&self, ink: &Ink) -> gpui::Stateful<gpui::Div> {
        let context = self.context();
        let current = self.flow.section_index(&context);
        let total = self.flow.sections(&context).len();
        let label = tf(
            "Step {current} of {total}",
            &[
                ("current", &(current + 1).to_string()),
                ("total", &total.to_string()),
            ],
        );
        div()
            .id("onboarding-progress")
            .a11y(crate::primitives::a11y::Role::Group, label.clone())
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(space::L))
            .pt(px(space::XL))
            .when(self.flow.redo, |row| row.mr(px(space::XL)))
            .child(
                TextRole::SupportingEmphasis
                    .apply(div())
                    .flex_none()
                    .text_color(ink.subtitle)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .gap(px(space::XS))
                    .children((0..total).map(|index| {
                        div()
                            .flex_1()
                            .h(px(space::XS))
                            .rounded_full()
                            .bg(if index <= current {
                                ink.p.form_accent
                            } else {
                                ink.progress_track
                            })
                    })),
            )
    }

    fn welcome_change(&mut self, msg: Msg, _: &mut Window, cx: &mut Context<Self>) {
        if let Msg::Store(Action::UpdateSettings { patch, .. }) = msg {
            self.change(patch.0.into_iter().collect(), true, cx);
        }
    }

    pub(super) fn welcome(&self, cx: &mut Context<Self>) -> gpui::Div {
        let ink = self.ink();
        let emit = Emit::new(cx.entity().downgrade(), Self::welcome_change);
        let next = self.listen(cx, |this, window, cx| this.forward(window, cx));
        let start = self.listen(cx, |this, window, cx| {
            this.forward(window, cx);
            this.finish(window, cx);
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .debug_selector(|| "onboarding-welcome".into())
            .child(div().w_full().max_w(px(COLUMN * 2.)).child(self.header(cx)))
            .child(
                div()
                    .id("welcome-scroll")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .min_h_full()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .flex_none()
                                    .w_full()
                                    .max_w(px(COLUMN * 2.))
                                    .px(px(COLUMN_PAD))
                                    .py(px(space::XXXL))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(space::HUGE))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(space::L))
                                            .items_center()
                                            .child(img(mark_image()).size(px(space::HUGE * 2.)))
                                            .child(parts::step_title("Welcome to Yukon", &ink))
                                            .child(
                                                TextRole::Body.apply(div())
                                                    .text_color(ink.subtitle)
                                                    .child(t("Choose your theme. You can change it later in Settings.")),
                                            ),
                                    )
                                    .child(browser_theme::setup_appearance(&ink.p, &self.state.settings, &emit))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(space::L))
                                            .when(!self.flow.redo, |row| {
                                                row.child(flow_buttons::secondary_button(
                                                    "onboarding-start", "Start browsing", false, &ink.actions, start,
                                                ))
                                            })
                                            .child(flow_buttons::primary_button(
                                                "onboarding-next", "Continue", true, false, &ink.actions, next,
                                            )),
                                    ),
                            ),
                    ),
            )
    }
}
