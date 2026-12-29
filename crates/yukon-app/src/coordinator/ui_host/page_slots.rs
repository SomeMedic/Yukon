use super::{AppCoordinator, Rect, TabId, WindowId};

impl AppCoordinator {
    pub(super) fn update_page_slots(
        &self,
        window: WindowId,
        frames: Vec<(TabId, Rect)>,
        holes: Vec<(TabId, yukon_engine::PageHole)>,
    ) {
        if self.store.snapshot().window(window.as_str()).is_none() {
            return;
        }
        let holes = if crate::popup_host::needs_page_holes(self.backend()) {
            holes
        } else {
            Vec::new()
        };
        let mut bridge = self.bridge.lock();
        if self.is_shutting_down() && !bridge.asks_in(&frames) {
            return;
        }
        let same_holes = bridge
            .page_holes
            .get(&window)
            .map_or(holes.is_empty(), |known| known == &holes);
        if bridge.page_slots.get(&window) == Some(&frames) && same_holes {
            return;
        }
        bridge.page_slots.insert(window.clone(), frames);
        if holes.is_empty() {
            bridge.page_holes.remove(&window);
        } else {
            bridge.page_holes.insert(window, holes);
        }
        drop(bridge);
        self.mark_dirty();
    }
}
