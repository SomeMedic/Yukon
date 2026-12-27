use super::*;
use yukon_theme::layout::access::profiles;

impl PushButton {
    pub(crate) fn profile_choice(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        checked: bool,
        highlighted: bool,
        p: &Palette,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        Self::surface(id, label, handler)
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap(px(profiles::ROW_GAP))
            .px(px(profiles::ROW_PAD))
            .rounded(px(profiles::row_radius(p.browser_theme)))
            .cursor_pointer()
            .when(checked, |row| row.bg(p.row_selected))
            .when(highlighted, |row| row.bg(p.row_hover))
    }
}
