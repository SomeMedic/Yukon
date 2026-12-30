use super::browser_window::BrowserWindowView;
use crate::scale::logical_point;
use gpui::{AnyElement, Context, FocusHandle, Window};
use yukon_state::tabs::Tab;
use yukon_state::{ProfileId, TabId};

mod keys;
mod render;

pub(crate) use keys::interceptor;

gpui::actions!(yukon_ui, [OpenWheel]);

#[derive(Default)]
pub(crate) struct Wheel {
    available: bool,
    active: Option<Session>,
}

struct Session {
    origin: Origin,
    anchor: Option<(f32, f32)>,
    focus: FocusHandle,
    selection: Option<usize>,
}

#[derive(PartialEq, Eq)]
struct Origin {
    tab: TabId,
    profile: ProfileId,
    generation: u64,
    navigation: u64,
    web: bool,
}

impl Origin {
    fn new(tab: &Tab) -> Self {
        Self {
            tab: tab.id.clone(),
            profile: tab.profile_id.clone(),
            generation: tab.profile_generation,
            navigation: tab.page.nav_seq,
            web: !tab.shows_new_tab()
                && (tab.url.starts_with("https://") || tab.url.starts_with("http://")),
        }
    }

    fn current(&self, view: &BrowserWindowView) -> bool {
        view.shown_profile == self.profile
            && view
                .active_tab()
                .is_some_and(|tab| *self == Self::new(&tab))
    }
}

impl BrowserWindowView {
    fn wheel_blocked(&self) -> bool {
        self.removed
            || self.report_sheet.is_some()
            || self.host.private_lock(&self.window_id).is_some()
            || self.host.curtain(&self.window_id).is_some()
            || self.active_tab().is_none_or(|tab| {
                tab.is_incognito()
                    || tab.live.peek
                    || tab.profile_id != self.shown_profile
                    || self.host.private_tab_locked(&tab.id)
            })
    }

    pub(crate) fn wheel_layer(
        &mut self,
        available: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.wheel.available =
            available && self.report_sheet.is_none() && !self.removed && window.is_window_active();
        let session = self.wheel.active.as_ref()?;
        if !self.wheel.available
            || !session.origin.current(self)
            || !session.focus.is_focused(window)
        {
            self.wheel.active = None;
            return None;
        }
        Some(render::layer(session, &self.look.p, window, cx))
    }

    pub(crate) fn on_open_wheel(
        &mut self,
        _: &OpenWheel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.active_tab() else { return };
        if self.wheel_blocked() || !window.is_window_active() {
            return;
        }
        let anchor = window
            .pointer_over_page()
            .or_else(|| (!self.pointer_exited).then(|| window.mouse_position()))
            .map(logical_point);
        let focus = cx.focus_handle();
        self.host.take_keyboard_from_page(window.window_handle());
        window.focus(&focus, cx);
        self.wheel.active = Some(Session {
            origin: Origin::new(&tab),
            anchor,
            focus,
            selection: None,
        });
        cx.notify();
    }

    fn wheel_finish(&mut self, choice: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.wheel.active.take() else {
            return;
        };
        cx.notify();
        if self.wheel.available
            && !self.wheel_blocked()
            && session.origin.current(self)
            && window.is_window_active()
            && let Some(index) = choice
            && let Some(item) = render::commands(session.origin.web).get(index)
        {
            self.run_command(item.command.id(), window, cx);
        }
    }

    fn wheel_select(&mut self, choice: Option<usize>, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.wheel.active
            && session.selection != choice
        {
            session.selection = choice;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
