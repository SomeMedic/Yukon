use super::*;
use crate::primitives::tokens::opacity;
use gpui::{ScrollDelta, ScrollEvent, ScrollPhase};

#[derive(Default)]
pub(super) struct Cursor {
    index: usize,
    travel: f32,
}

impl Cursor {
    fn turn(&mut self, len: usize, forward: bool) {
        self.travel = 0.;
        if len > 1 {
            let step = if forward { 1 } else { len - 1 };
            self.index = (self.index.min(len - 1) + step) % len;
        }
    }

    fn scroll(&mut self, len: usize, event: &ScrollEvent) -> bool {
        if len < 2 || event.momentum_phase != ScrollPhase::None {
            return false;
        }
        if matches!(
            event.gesture_phase,
            ScrollPhase::Ended | ScrollPhase::Cancelled
        ) {
            self.travel = 0.;
            return false;
        }
        let (x, y, step) = match event.delta {
            ScrollDelta::Lines(p) => (p.x, p.y, 1.),
            ScrollDelta::Pixels(p) => (
                crate::scale::points(p.x),
                crate::scale::points(p.y),
                tools::TURN_DISTANCE,
            ),
        };
        let delta = if y.abs() >= x.abs() { y } else { x };
        if !delta.is_finite() || delta == 0. {
            return false;
        }
        if event.gesture_phase == ScrollPhase::Began || self.travel.signum() != delta.signum() {
            self.travel = 0.;
        }
        self.travel += delta;
        if self.travel.abs() < step {
            return false;
        }
        self.turn(len, self.travel < 0.);
        true
    }
}

pub(super) fn render(hub: &Hub, ui: &Entity<Hub>, p: &Palette) -> Option<AnyElement> {
    let cards = &hub.session.panel.cards;
    let len = cards.len();
    let index = hub.deck.index.min(len.checked_sub(1)?);
    let card = &cards[index];
    let action = card.action.clone();
    let remove = card.remove.clone();
    let turn = |forward| {
        let ui = ui.clone();
        let (name, glyph, label) = if forward {
            ("stack-next", Icon::ChevronRight, t("Next"))
        } else {
            ("stack-prev", Icon::ChevronLeft, t("Previous"))
        };
        IconButton::new(name, glyph, p)
            .selector(name)
            .label(label)
            .disabled(len < 2)
            .on_click(move |_, _, cx| {
                ui.update(cx, |hub, cx| {
                    hub.deck.turn(len, forward);
                    cx.notify()
                })
            })
            .tooltip(label, p)
    };
    let wheel = ui.clone();
    let show = ui.clone();
    let drop_card = ui.clone();
    let rear = (len - 1).min(2);
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .debug_selector(|| "stack-deck".into())
                    .pt(px(rear as f32 * space::S))
                    .on_scroll(move |event, _, cx| {
                        if len > 1 {
                            cx.stop_propagation();
                            wheel.update(cx, |hub, cx| {
                                if hub.deck.scroll(len, event) {
                                    cx.notify()
                                }
                            });
                        }
                    })
                    .children((0..rear).map(|n| {
                        let inset = (rear - n) as f32 * space::L;
                        div()
                            .absolute()
                            .top(px(n as f32 * space::S))
                            .left(px(inset))
                            .right(px(inset))
                            .h(px(space::XXXL))
                            .rounded_t(px(radius::card()))
                            .bg(p.panel.blend(p.accent.opacity(if n == 0 {
                                opacity::MARKER
                            } else {
                                opacity::MUTED
                            })))
                    }))
                    .child(
                        PushButton::press_target(
                            "stack-view",
                            card.title.clone(),
                            move |_, _, cx| {
                                show.update(cx, |hub, cx| {
                                    hub.request(Tool::Stack, action.clone(), cx)
                                });
                            },
                        )
                        .debug_selector(move || format!("stack-card-{index}"))
                        .p(px(space::XL))
                        .rounded(px(radius::card()))
                        .border_1()
                        .border_color(p.accent.opacity(opacity::MARKER))
                        .bg(p.panel.blend(p.accent.opacity(opacity::WASH)))
                        .hover(|el| el.border_color(p.accent))
                        .child(
                            TextRole::Caption
                                .apply(div())
                                .text_color(p.text_secondary)
                                .truncate()
                                .child(card.site.clone()),
                        )
                        .child(
                            TextRole::Heading
                                .apply(div())
                                .text_color(p.text)
                                .truncate()
                                .child(card.title.clone()),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .child(turn(false))
                    .child(
                        TextRole::Supporting
                            .apply(div())
                            .text_color(p.text)
                            .child(format!("{} / {len}", index + 1)),
                    )
                    .child(turn(true))
                    .child(div().flex_1())
                    .child(
                        PushButton::new("stack-remove", t("Remove from stack"), p).on_click(
                            move |_, _, cx| {
                                drop_card.update(cx, |hub, cx| {
                                    hub.request(Tool::Stack, remove.clone(), cx)
                                });
                            },
                        ),
                    ),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests;
