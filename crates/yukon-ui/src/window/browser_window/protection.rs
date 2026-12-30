use super::*;
use crate::fieldkit::LockScope;
use crate::i18n::t;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{space, typography::TextRole};

#[derive(Default)]
pub(super) struct LockView {
    target: Option<(LockScope, ProfileId, Option<TabId>)>,
    pending: Option<Task<()>>,
    retry: bool,
}

impl BrowserWindowView {
    pub(super) fn render_exclusive(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(scope) = self.host.private_lock(&self.window_id) {
            self.shield_window_title(window);
            self.cinema = None;
            return Some(self.render_private_lock(scope, window, cx));
        }
        self.protection = Default::default();
        if let Some(mode) = self.host.curtain(&self.window_id) {
            self.shield_window_title(window);
            self.cinema = None;
            return Some(self.render_curtain(mode, window, cx));
        }
        self.cinema.as_ref()?;
        self.render_cinema(window, cx)
    }

    fn request_unlock(&mut self, cx: &mut Context<Self>) {
        if self.protection.pending.is_some() || self.protection.target.is_none() {
            return;
        }
        let receiver = self.host.unlock_private(&self.window_id);
        self.protection.retry = false;
        self.protection.pending = Some(cx.spawn(async move |this, cx| {
            let success = receiver.await.unwrap_or(false);
            let _ = this.update(cx, |view, cx| {
                view.protection.pending = None;
                view.protection.retry = !success;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn render_private_lock(
        &mut self,
        scope: LockScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target = (
            scope,
            self.shown_profile.clone(),
            self.active_tab().map(|tab| tab.id.clone()),
        );
        if self.protection.target.as_ref() != Some(&target) {
            self.protection = LockView {
                target: Some(target),
                ..Default::default()
            };
            self.host.close_popover();
            self.native_popovers = Default::default();
            self.host.take_keyboard_from_page(window.window_handle());
            window.focus(&self.focus, cx);
        }
        if !self.overlay_state.occludes_page {
            self.host.set_page_inert(self.window_id.clone(), true);
        }
        self.overlay_state.keyboard_overlay_open = true;
        self.overlay_state.occludes_page = true;
        self.natives.release_retired(self.gpui_window, cx);
        self.popup_natives.release_retired(self.gpui_window, cx);
        self.drawn_pages.begin();
        let p = self.look.p;
        let mut background = p.panel;
        background.a = 1.;
        let pending = self.protection.pending.is_some();
        let title = match scope {
            LockScope::Tab => t("Tab locked"),
            LockScope::Workspace => t("Workspace locked"),
        };
        let detail = if self.protection.retry {
            t("Authentication did not finish. Your content is still locked.")
        } else {
            t("Confirm your identity on this device to continue.")
        };
        let action = if pending {
            t("Waiting for confirmation…")
        } else {
            t("Unlock")
        };
        div()
            .id("browser-window")
            .debug_selector(|| "private-lock".into())
            .track_focus(&self.focus)
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::L))
            .p(px(space::XL))
            .bg(background)
            .font_family(ui_font())
            .text_color(p.text)
            .on_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter"
                    && !event.is_held
                    && event.keystroke.modifiers == gpui::Modifiers::default()
                {
                    view.request_unlock(cx);
                    cx.stop_propagation();
                }
            }))
            .child(icon(Icon::Lock, space::HUGE, p.accent))
            .child(TextRole::Heading.apply(div()).text_center().child(title))
            .child(
                TextRole::Body
                    .apply(div())
                    .text_color(p.text_secondary)
                    .text_center()
                    .child(detail),
            )
            .child(
                div().pt(px(space::M)).child(
                    PushButton::new("unlock-private", action, &p)
                        .selector("unlock-private")
                        .kind(ButtonKind::Primary)
                        .disabled(pending)
                        .on_click(cx.listener(|view, _, _, cx| view.request_unlock(cx))),
                ),
            )
            .into_any_element()
    }
}

impl BrowserWindowView {
    pub(super) fn shield_window_title(&mut self, window: &mut Window) {
        self.wheel = Default::default();
        if self.title != "Yukon" {
            window.set_window_title("Yukon");
            self.title = "Yukon".into();
        }
    }

    pub(super) fn sync_window_title(&mut self, window: &mut Window) {
        if self
            .switch_hold
            .as_ref()
            .is_some_and(|hold| hold.outgoing.is_some())
        {
            return;
        }
        let title = self
            .active_tab()
            .map(|tab| tab.display_title())
            .unwrap_or_else(|| "Yukon".to_owned());
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
    }
}
