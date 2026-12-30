use super::{BrowserWindowView, OpenWheel, render::COUNT};
use crate::keybindings::pressed_modifiers_on;
use gpui::{App, Context, KeyDownEvent, Keystroke, Subscription, Window};
use yukon_state::platform_copy::{Platform, command_wheel_shortcut};
use yukon_state::shortcuts::Key;

pub(crate) fn interceptor(window: &Window, cx: &mut Context<BrowserWindowView>) -> Subscription {
    let owner = window.window_handle().window_id();
    let view = cx.weak_entity();
    cx.take_keys_before_native_views(move |event, window, cx| {
        if owner != window.window_handle().window_id()
            || !shortcut(&event.keystroke, crate::platform::current(cx))
        {
            return false;
        }
        view.update(cx, |view, cx| view.toggle_wheel(event, window, cx))
            .unwrap_or(false)
    })
}

pub(super) fn shortcut(key: &Keystroke, platform: Platform) -> bool {
    let Ok(ch) = key.key.parse::<char>() else {
        return false;
    };
    let binding = command_wheel_shortcut();
    binding.key == Key::Char(if ch == 'н' { 'y' } else { ch })
        && binding.modifiers == pressed_modifiers_on(platform, &key.modifiers)
}

fn reserved(key: &Keystroke, window: &Window, cx: &App) -> bool {
    let (bindings, pending) = cx
        .key_bindings()
        .borrow()
        .bindings_for_input(std::slice::from_ref(key), &window.context_stack());
    pending || !bindings.is_empty() || window.has_pending_keystrokes()
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Input {
    Select(usize),
    Finish(Option<usize>),
}

pub(super) fn input(key: &Keystroke, selection: Option<usize>) -> Option<Input> {
    let m = key.modifiers;
    if m.platform || m.alt || m.control || (m.shift && key.key != "tab") {
        return None;
    }
    let next = || selection.map_or(0, |i| (i + 1) % COUNT);
    let previous = || (selection.unwrap_or(0) + COUNT - 1) % COUNT;
    Some(match key.key.as_str() {
        "escape" => Input::Finish(None),
        "tab" if m.shift => Input::Select(previous()),
        "tab" | "right" | "down" => Input::Select(next()),
        "left" | "up" => Input::Select(previous()),
        "enter" | "space" => Input::Finish(selection),
        number => {
            let [digit @ b'1'..=b'8'] = number.as_bytes() else {
                return None;
            };
            Input::Finish(Some(usize::from(digit - b'1')))
        }
    })
}

impl BrowserWindowView {
    fn toggle_wheel(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if event.prefer_character_input
            || !self.wheel.available
            || self.wheel_blocked()
            || reserved(&event.keystroke, window, cx)
            || !self.host.atmosphere(&self.shown_profile).wheel
        {
            return false;
        }
        if !event.is_held {
            if self.wheel.active.is_some() {
                self.wheel_finish(None, window, cx);
            } else {
                self.on_open_wheel(&OpenWheel, window, cx);
            }
        }
        true
    }

    pub(crate) fn on_wheel_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if shortcut(&event.keystroke, crate::platform::current(cx)) {
            if self.toggle_wheel(event, window, cx) {
                cx.stop_propagation();
            }
            return;
        }
        let Some(session) = self.wheel.active.as_ref() else {
            return;
        };
        if !session.focus.is_focused(window) {
            return;
        }
        if let Some(action) = input(&event.keystroke, session.selection) {
            cx.stop_propagation();
            match action {
                Input::Select(index) => self.wheel_select(Some(index), cx),
                Input::Finish(index) if !event.is_held => self.wheel_finish(index, window, cx),
                Input::Finish(_) => {}
            }
        }
    }
}
