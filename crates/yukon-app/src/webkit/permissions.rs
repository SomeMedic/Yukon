use crate::coordinator::AppCoordinator;
use yukon_engine::PermissionResult;
use yukon_state::TabId;
pub use yukon_webkit::permissions::*;

impl AppCoordinator {
    pub(crate) fn webkit_capture_answers_loaded(&self, id: u64) {
        let Some((tab, request)) = capture_request(id) else {
            return;
        };
        if self.accepted_for_webkit_tab(&tab, &request) {
            resolve(&request.id, true);
            return;
        }
        if self.bridge.lock().prompts.permission(&tab, &request) {
            self.publish_prompts(&tab);
        }
    }

    pub(crate) fn webkit_resolve_capture_permission(
        &self,
        request_id: &str,
        result: PermissionResult,
        remember: bool,
    ) -> Option<bool> {
        if !request_id.starts_with(REQUEST_PREFIX) {
            return None;
        }
        let allowed = result == PermissionResult::Accept;
        let Some((profile, origin, kinds)) = resolve(request_id, allowed) else {
            return Some(false);
        };
        if remember && result != PermissionResult::Dismiss {
            for kind in kinds {
                self.forget_webkit_permission(&profile, &origin, Some(&kind));
                self.set_webkit_answer(&profile, &origin, &kind, Some(allowed));
            }
        }
        Some(true)
    }

    pub(crate) fn stop_blocked_webkit_capture(&self, tab: &TabId, kind: &str) {
        if kind != "camera" && kind != "microphone" {
            return;
        }
        let Some((profile, origin)) = self.webkit_page_profile(tab) else {
            return;
        };
        for live in blocked_captures(&profile, &origin, kind) {
            super::page::stop_capture(&live, kind);
            yukon_telemetry::counts::count("webkit_captures_stopped_on_block");
        }
    }
}
