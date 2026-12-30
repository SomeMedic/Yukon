use super::*;

pub(super) fn plugin_key_interceptor(
    host: Arc<dyn UiHost>,
    window: &Window,
    window_id: WindowId,
    cx: &mut Context<BrowserWindowView>,
) -> Subscription {
    let me = window.window_handle().window_id();
    let id = window_id.clone();
    let before = host.clone();
    let intercepted = cx.intercept_keystrokes(move |event, window, cx| {
        if !event.is_held && take_plugin_key(host.as_ref(), me, &id, &event.keystroke, window, cx) {
            cx.stop_propagation();
        }
    });
    let before_page = cx.take_keys_before_native_views(move |event, window, cx| {
        !event.is_held
            && take_plugin_key(
                before.as_ref(),
                me,
                &window_id,
                &event.keystroke,
                window,
                cx,
            )
    });
    let interrupted = window.on_key_sequence_interrupted(move |_, cx| {
        keybindings::plugins::cancel_pending(Some(me), cx);
    });
    Subscription::join(Subscription::join(intercepted, before_page), interrupted)
}

fn take_plugin_key(
    host: &dyn UiHost,
    me: gpui::WindowId,
    window_id: &WindowId,
    keystroke: &gpui::Keystroke,
    window: &Window,
    cx: &mut App,
) -> bool {
    if window.window_handle().window_id() != me
        || !crate::keybindings::plugins::has_live_bindings(cx)
        || host.private_lock(window_id).is_some()
        || host.curtain(window_id).is_some()
    {
        return false;
    }
    crate::keybindings::plugins::dispatch_live_in(
        Some(me),
        crate::keybindings::plugins::Stroke::from_keystroke(keystroke),
        crate::sidebar::motion_clock::now(),
        crate::chrome_slots::private_window(window_id.as_str()),
        cx,
    )
}
