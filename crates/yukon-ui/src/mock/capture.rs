use super::{CaptureEdit, CaptureMode, HostCall, HostTopics, MockUiHost};
use crate::window::capture::{CaptureLookup, CaptureShown};

impl MockUiHost {
    pub fn set_capture_reply(&self, mode: CaptureMode, text: &str) {
        let mut recorded = self.recorded.lock();
        recorded.capture_mode = mode;
        recorded.capture_text = text.to_owned();
    }

    pub(super) fn reply_to_capture(&self, frame: u64, edit: CaptureEdit) -> bool {
        let recorded = self.recorded.lock();
        let Some(shown) = recorded
            .capture_shown
            .as_ref()
            .filter(|s| s.current && s.frame == frame)
        else {
            return false;
        };
        match (recorded.capture_mode, edit) {
            (CaptureMode::Shot, CaptureEdit::Select(rect, send)) => shown
                .crop_bgra(rect)
                .is_some_and(|image| send.send(image).is_ok()),
            (CaptureMode::Ocr, CaptureEdit::Recognize(_, send)) => {
                send.send(Ok(recorded.capture_text.clone())).is_ok()
            }
            _ => false,
        }
    }

    pub fn set_capture_shown(&self, shown: Option<CaptureShown>) {
        self.recorded.lock().capture_shown = shown;
        self.signal.emit(HostTopics::PAGE | HostTopics::PICTURES);
    }

    pub fn answer_capture_lookup(&self, lookup: CaptureLookup) {
        if let Some(shown) = self.recorded.lock().capture_shown.as_mut() {
            shown.lookup = Some(lookup);
        }
        self.signal.emit(HostTopics::PAGE | HostTopics::PICTURES);
    }

    pub(super) fn close_capture(&self, call: HostCall) {
        {
            let mut recorded = self.recorded.lock();
            recorded.capture_shown = None;
            recorded.calls.push(call);
        }
        self.signal.emit(HostTopics::PAGE | HostTopics::PICTURES);
    }

    pub(super) fn handle_capture_command(&self, command: crate::host::CaptureCommand) {
        use crate::host::CaptureCommand;
        match command {
            CaptureCommand::End(window) => {
                self.close_capture(HostCall::EndCapture(window));
            }
            CaptureCommand::Scrolled(window) => {
                if let Some(shown) = self.recorded.lock().capture_shown.as_mut() {
                    shown.current = false;
                }
                self.record(HostCall::CaptureScrolled(window));
            }
            CaptureCommand::Refresh(window) => {
                self.record(HostCall::RefreshCapture(window));
            }
            CaptureCommand::Lookup { window, ask, point } => {
                self.record(HostCall::CaptureLookup { window, ask, point });
            }
        }
    }
}
