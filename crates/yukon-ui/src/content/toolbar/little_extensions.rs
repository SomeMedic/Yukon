use super::{
    Bar, ToolbarAction, TrailingItems, ink_for, items_fitting, items_width, trailing_items,
    trailing_row,
};
use crate::window::chrome::Chrome;
use yukon_state::tabs::Tab;
use yukon_theme::layout::toolbar;
use gpui::{AnyElement, IntoElement, Styled};

pub(crate) struct LittleExtensions {
    actions: Vec<ToolbarAction>,
    items: TrailingItems,
    row: toolbar::ToolbarRow,
}

impl LittleExtensions {
    pub(crate) fn new(c: &Chrome, room: f32) -> Option<Self> {
        c.active?;
        let list = c.host.extensions(&c.window.id);
        let popup = c.host.extension_popup(&c.window.id);
        let actions = crate::content::toolbar_extensions::toolbar_actions(
            &list,
            popup.as_ref().map(|p| p.extension_id.as_str()),
        );
        let row = toolbar::ToolbarRow {
            extension_button: crate::little_yukon::small_chrome::SMALL_BAR_BUTTON,
            button_radius: yukon_theme::tokens::radius::toolbar(),
            ..toolbar::REGULAR
        };
        let limit = items_fitting(&row, room);
        let more = list.items.iter().any(|item| item.enabled && !item.pinned);
        let mut items = trailing_items(false, actions.len(), limit);
        if more && limit > 0 {
            items.overflow = true;
            items.actions = items.actions.min(limit - 1);
        }
        (items.count() > 0).then_some(Self {
            actions,
            items,
            row,
        })
    }

    pub(crate) fn width(&self) -> f32 {
        items_width(&self.row, self.items.count())
    }

    pub(crate) fn render(self, c: &Chrome, tab: &Tab) -> AnyElement {
        self.render_in(c, tab, ink_for(c, None), "little-extensions")
    }

    pub(crate) fn render_in(
        self,
        c: &Chrome,
        tab: &Tab,
        ink: super::ToolbarInk,
        id: &'static str,
    ) -> AnyElement {
        let bar = Bar {
            c,
            ink,
            row: &self.row,
            pressed: None,
        };
        trailing_row(&bar, tab, &self.actions, self.items, Some(0), id)
            .flex_none()
            .into_any_element()
    }
}
