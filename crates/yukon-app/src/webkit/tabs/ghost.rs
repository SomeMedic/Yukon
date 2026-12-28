use super::*;

impl AppCoordinator {
    pub(super) fn handle_ghost_event(&self, tab: &TabId, event: &WebKitEvent) -> bool {
        match event {
            WebKitEvent::Navigation(nav) => {
                self.dispatch_quietly(Action::UpdatePage {
                    tab: tab.clone(),
                    update: PageUpdate {
                        url: Some(nav.committed_url.clone()),
                        loading: Some(nav.loading),
                        can_go_back: Some(nav.can_go_back),
                        can_go_forward: Some(nav.can_go_forward),
                        progress: (!nav.loading).then_some(0.0),
                        ..PageUpdate::default()
                    },
                });
            }
            WebKitEvent::Committed { .. } => {
                self.bridge.lock().webkit.webkit_listed.remove(tab);
                self.clear_webkit_crash(tab);
            }
            WebKitEvent::OpenPopup { held, .. } => page::drop_held(held),
            WebKitEvent::Progress(_)
            | WebKitEvent::Zoom(_)
            | WebKitEvent::FindMatches(_, _)
            | WebKitEvent::Media { .. }
            | WebKitEvent::Fullscreen(_)
            | WebKitEvent::WindowClose
            | WebKitEvent::UnclaimedEscape
            | WebKitEvent::PersonInput
            | WebKitEvent::Crashed => return false,
            _ => {}
        }
        true
    }
}
