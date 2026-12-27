use super::BrowserWindowView;
use crate::msg::Msg;
use gpui::{Context, Window};
use yukon_state::WindowId;

impl BrowserWindowView {
    fn shown_two_button_toast(&self) -> Option<u64> {
        let browser = self.state.window(self.window_id.as_str())?;
        crate::popovers::toast::focus_owner(
            crate::popovers::toast::shown_toasts(&self.state, browser),
            &self.ui.toast_hold,
        )
    }

    pub(super) fn toast_focus_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self
            .toast_focus
            .iter()
            .any(|handle| handle.is_focused(window));
        let id = match (
            focused,
            self.ui.toast_hold.focused,
            self.shown_two_button_toast(),
        ) {
            (true, _, Some(id)) => id,
            (false, Some(id), _) => id,
            _ => return,
        };
        self.handle(
            Msg::ToastHeld {
                id,
                by: crate::popovers::toast::HoldBy::Focus,
                held: focused,
            },
            window,
            cx,
        );
    }

    pub(super) fn tab_into_toast(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_toast = self
            .toast_focus
            .iter()
            .any(|handle| handle.is_focused(window));
        let modifiers = event.keystroke.modifiers;
        if event.keystroke.key != "tab"
            || modifiers.control
            || modifiers.alt
            || modifiers.platform
            || modifiers.function
        {
            return;
        }
        let back = modifiers.shift;
        let on_root = window
            .focused(cx)
            .is_none_or(|focused| focused == self.focus);
        if self.shown_two_button_toast().is_none() || !(on_toast || on_root) {
            let on_chrome_stop = window.focused(cx).is_some_and(|focused| focused.tab_stop);
            if crate::sidebar::app_menu::shown_on(crate::platform::current(cx))
                && (on_root || on_chrome_stop)
            {
                cx.stop_propagation();
                yukon_telemetry::counts::count("chrome_tab_moves");
                if back {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            }
            return;
        }
        cx.stop_propagation();
        let target = match (on_toast, back) {
            (false, false) => 0,
            (false, true) => 1,
            (true, _) => usize::from(self.toast_focus[0].is_focused(window)),
        };
        window.focus(&self.toast_focus[target], cx);
    }

    pub(super) fn schedule_toasts(
        &mut self,
        toasts: &std::collections::VecDeque<yukon_state::windows::Toast>,
        cx: &mut Context<Self>,
    ) {
        let live_ids: Vec<u64> = toasts
            .iter()
            .filter(|toast| {
                crate::popovers::toast::still_shown(&self.state, &self.window_id, toast)
            })
            .map(|toast| toast.id)
            .collect();
        for _ in 0..crate::popovers::toast::note_stacked_arrivals(&live_ids, &mut self.toast_seen) {
            yukon_telemetry::counts::count("toasts_stacked");
        }
        self.toast_seen.retain(|id| live_ids.contains(id));
        self.toast_timers.schedule(
            &self.state,
            &self.host,
            &self.window_id,
            toasts,
            &mut self.ui.toast_hold,
            &mut self.toast_stack,
            Self::toast_deadline_reached,
            cx,
        );
    }

    fn toast_deadline_reached(&mut self, window: WindowId, id: u64, cx: &mut Context<Self>) {
        self.toast_timers.deadline_reached(
            &self.state,
            &self.host,
            window,
            id,
            &mut self.ui.toast_hold,
            &mut self.toast_stack,
            Self::toast_deadline_reached,
            Self::toast_left,
            cx,
        );
    }

    fn toast_left(&mut self, window: WindowId, id: u64, cx: &mut Context<Self>) {
        self.toast_timers.left(
            &self.state,
            &self.host,
            window,
            id,
            &mut self.ui.toast_hold,
            &mut self.toast_stack,
            Self::toast_deadline_reached,
            Self::toast_left,
            cx,
        );
    }

    #[cfg(test)]
    pub(crate) fn toast_leaving_since(&self, id: u64) -> Option<i64> {
        self.toast_stack.leaving_since(id)
    }

    #[cfg(test)]
    pub(crate) fn toast_timers_armed(&self) -> usize {
        self.toast_timers.pending()
    }

    #[cfg(test)]
    pub(crate) fn forget_toast_paint(&mut self) {
        self.toast_stack = crate::popovers::toast::ToastStack::default();
    }
}
