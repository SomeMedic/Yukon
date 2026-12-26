use yukon_state::WindowId;

impl crate::coordinator::AppCoordinator {
    pub(crate) fn close_little_yukon_for_app_link(&self, window: &WindowId) {
        let little = self
            .store()
            .snapshot()
            .window(window.as_str())
            .is_some_and(|w| w.kind == yukon_state::windows::WindowKind::LittleYukon);
        let closing = self.engine_window(window).is_some_and(|engine_window| {
            self.bridge
                .lock()
                .closing_windows
                .contains_key(&engine_window)
        });
        if !little || closing {
            return;
        }
        log::info!("a page in Little Yukon opened another app, so its window closes");
        yukon_telemetry::counts::count("little_yukon_app_link_closes");
        yukon_ui::UiHost::request_window_close(self, window.clone());
    }
}
