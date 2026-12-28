use super::*;
use crate::i18n::{t, tf};
use crate::msg::{Emit, Msg};
use crate::primitives::tokens::{space, typography::TextRole};
use crate::settings::panes::browser_theme;
use crate::primitives::tokens::shadows;
use yukon_theme::BrowserTheme;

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
            .when(self.flow.step != Step::Welcome, |row| row.pt(px(space::XL)))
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
                            .bg(ink.separator)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(gpui::relative(
                                        (self.scene.progress - index as f32).clamp(0., 1.),
                                    ))
                                    .bg(ink.p.form_accent),
                            )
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
        let reveal = self.scene.reveal;
        let theme = ink.p.browser_theme;
        let hero = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .items_center()
            .text_center()
            .child(
                img(crate::ntp::yukon_logo())
                    .size(px(space::HUGE * 2.))
                    .relative()
                    .top(px(-space::XL * (1. - reveal))),
            )
            .child(
                div()
                    .text_size(px(36.))
                    .line_height(px(44.))
                    .font_weight(if theme == BrowserTheme::Carbon {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::BOLD
                    })
                    .when(theme == BrowserTheme::Canoe, |el| el.font_family("Georgia"))
                    .child(t("Welcome to Yukon")),
            )
            .child(
                TextRole::Body
                    .apply(div())
                    .text_color(ink.subtitle)
                    .child(t("Choose your theme. You can change it later in Settings.")),
            );
        let actions = div()
            .w_full()
            .border_t(px(parts::PANEL_BORDER))
            .border_color(ink.separator)
            .pt(px(space::XXXL))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(space::L))
            .when(!self.flow.redo, |row| {
                row.child(flow_buttons::secondary_button(
                    "onboarding-start",
                    "Start browsing",
                    false,
                    &ink.actions,
                    start,
                ))
                .child(div().flex_1())
            })
            .child(flow_buttons::primary_button(
                "onboarding-next",
                "Continue",
                true,
                false,
                &ink.actions,
                next,
            ));
        let panel = div()
            .flex_none()
            .relative()
            .top(px(space::XXL * (1. - reveal)))
            .opacity(reveal)
            .w_full()
            .max_w(px(COLUMN * 2.))
            .rounded(px(theme.radius() + space::M))
            .border(px(parts::PANEL_BORDER))
            .border_color(ink.separator)
            .bg(scene::paper(&ink))
            .shadow(shadows(
                &yukon_theme::tokens::onboarding::PREVIEW_PANE_SHADOW,
                ink.dark,
            ))
            .shadow_outside_only()
            .child(self.header(cx))
            .child(
                div()
                    .px(px(COLUMN_PAD))
                    .pb(px(space::XXXL))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::XXXL))
                    .child(hero)
                    .child(browser_theme::setup_appearance(
                        &ink.p,
                        &self.state.settings,
                        &emit,
                    ))
                    .child(actions),
            );
        div()
            .size_full()
            .debug_selector(|| "onboarding-welcome".into())
            .child(
                div()
                    .id("welcome-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .min_h_full()
                            .p(px(space::XL))
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .child(panel),
                    ),
            )
    }
}
