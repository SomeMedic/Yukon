use super::{DIAL, LABEL, ThemeEditor};
use crate::look::Palette;
use crate::primitives::tokens::space;
use crate::scale::px;
use gpui::{AnyElement, div, prelude::*};

pub(super) fn label(text: &'static str, p: &Palette) -> AnyElement {
    div()
        .text_size(px(crate::primitives::tokens::type_size::small()))
        .text_color(p.text)
        .whitespace_nowrap()
        .child(crate::i18n::t(text))
        .into_any_element()
}

impl ThemeEditor {
    pub(super) fn row(&self, title: &'static str, control: AnyElement) -> AnyElement {
        div()
            .flex()
            .min_h(px(DIAL))
            .items_center()
            .gap(px(space::ML))
            .child(div().w(px(LABEL)).child(label(title, &self.p)))
            .child(div().flex_1().child(control))
            .into_any_element()
    }
}
