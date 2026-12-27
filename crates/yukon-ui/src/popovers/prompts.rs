use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div};
use yukon_state::tabs::Tab;
use yukon_theme::layout::panel;
use yukon_theme::tokens::popover_width;

use crate::msg::Msg;
use crate::scale::px;
use crate::site::parts::{PromptBody, emit_click, pill, prompt_body, prompt_popover};
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;

pub const WIDTH: f32 = popover_width::M;

pub fn request_id(tab: &Tab, index: usize) -> String {
    format!("{}#{index}", tab.id)
}

pub fn downloads_running(count: usize) -> SharedString {
    if count == 1 {
        crate::i18n::text("A download is still in progress")
    } else {
        crate::i18n::tf(
            "{count} downloads are still in progress",
            &[("count", &count.to_string())],
        )
        .into()
    }
}

pub fn close_with_downloads(c: &Chrome, page: Rect, count: usize) -> AnyElement {
    let body = prompt_body(
        c,
        PromptBody {
            icons: vec!["arrow.down.circle"],
            image: None,
            title: downloads_running(count),
            message: Some(crate::i18n::text("Closing this window cancels them.")),
            detail: Vec::new(),
            buttons: vec![
                pill(
                    c,
                    "close-downloads-cancel",
                    "Keep Window",
                    false,
                    emit_click(c, vec![Msg::ConfirmClose(false)]),
                ),
                pill(
                    c,
                    "close-downloads-confirm",
                    "Close Window",
                    true,
                    emit_click(c, vec![Msg::ConfirmClose(true)]),
                ),
            ],
        },
    );
    let left = crate::window::overlay_stage::centred_left(c.layout, page, WIDTH);
    let edge =
        crate::window::caption_buttons::page_top_clear_of_corner(c.layout, left, WIDTH, page.y);
    div()
        .absolute()
        .left(px(left))
        .top(px(edge + panel::POPOVER_MARGIN))
        .child(
            prompt_popover(
                c,
                "close-downloads",
                WIDTH,
                body,
                Some(emit_click(c, vec![Msg::ConfirmClose(false)])),
            )
            .animated_panel(c.p.panel),
        )
        .into_any_element()
}
