use yukon_ui::sidebar::edge_peek::SidebarEdgeWatch;

pub fn watch(
    _window: &gpui::Window,
    _window_id: yukon_state::WindowId,
    _watch: Option<(
        SidebarEdgeWatch,
        yukon_ui::sidebar::edge_peek::SidebarEdgeSink,
    )>,
    _background: bool,
) {
}
