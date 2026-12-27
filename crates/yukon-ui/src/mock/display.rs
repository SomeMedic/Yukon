use super::MockUiHost;
use yukon_state::TabId;

#[derive(Default)]
pub(super) struct DisplayPicker {
    pub(super) native: bool,
    pub(super) sources_calls: usize,
    pub(super) thumbnails_calls: usize,
}

impl MockUiHost {
    pub fn set_display_request(&self, tab: &TabId, request: crate::media::share::DisplayRequest) {
        self.display.lock().insert(tab.clone(), request);
        self.signal.emit(crate::host_data::HostTopics::PAGE);
    }

    pub fn set_native_display_picker(&self, enabled: bool) {
        self.recorded.lock().picker.native = enabled;
        self.signal.emit(crate::host_data::HostTopics::PAGE);
    }

    pub fn display_sources_calls(&self) -> usize {
        self.recorded.lock().picker.sources_calls
    }

    pub fn display_thumbnails_calls(&self) -> usize {
        self.recorded.lock().picker.thumbnails_calls
    }
}
