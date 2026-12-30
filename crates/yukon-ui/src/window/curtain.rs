use super::*;
use crate::fieldkit::Curtain;
use crate::i18n::t;
use crate::look::Palette;
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{icon_size, space, typography::TextRole};
use yukon_state::tabs::SecurityState;

fn matches_page(tab: &Tab, mode: &Curtain) -> bool {
    matches!(mode, Curtain::Present(id, nav) if *id == tab.id && presentable(tab, *nav))
}

pub(super) fn presentable(tab: &Tab, navigation: u64) -> bool {
    tab.page.navigation_seq() == Some(navigation)
        && !tab.is_incognito()
        && !tab.shows_new_tab()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && !tab.live.fullscreen
        && tab.live.navigation.is_none()
        && tab.live.account.is_none()
        && !matches!(
            tab.live.security,
            SecurityState::Internal | SecurityState::Dangerous
        )
        && (tab.url.starts_with("https://") || tab.url.starts_with("http://"))
}

impl BrowserWindowView {
    fn curtain_page(&self, mode: &Curtain, cx: &App) -> Option<(TabId, NativeView)> {
        let tab = self.state.active_tab(self.window_id.as_str())?;
        if tab.window_id != self.window_id
            || !matches_page(tab, mode)
            || self.state.shown_peek(self.window_id.as_str()).is_some()
            || self.state.split_of(tab.id.as_str()).is_some()
            || self.host.private_tab_locked(&tab.id)
            || !self.shows_current_page(&tab.id)
        {
            return None;
        }
        let page = self.natives.view_of(&tab.id, self.gpui_window, cx)?;
        Some((tab.id.clone(), page))
    }

    pub(super) fn render_curtain(
        &mut self,
        mode: Curtain,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let confirmation = window.use_keyed_state("presentation-exit", cx, |_, _| {
            self.host.close_popover();
            self.native_popovers = Default::default();
            false
        });
        self.natives.release_retired(self.gpui_window, cx);
        self.popup_natives.release_retired(self.gpui_window, cx);
        self.drawn_pages.begin();
        let confirming = *confirmation.read(cx);
        let page = if confirming {
            None
        } else {
            self.curtain_page(&mode, cx)
        };
        let hidden = page.is_none();
        if hidden
            && (!self.overlay_state.occludes_page || self.natives.page_holds_focus(window, cx))
        {
            self.host.take_keyboard_from_page(window.window_handle());
            window.focus(&self.focus, cx);
        }
        if self.overlay_state.occludes_page != hidden {
            self.host.set_page_inert(self.window_id.clone(), hidden);
        }
        self.overlay_state.occludes_page = hidden;
        self.overlay_state.keyboard_overlay_open = hidden;
        let p = self.look.p;
        let mut background = p.panel;
        background.a = 1.;
        let root = div()
            .id("browser-window")
            .debug_selector(|| "presentation".into())
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(background)
            .font_family(ui_font())
            .text_color(p.text);
        if confirming {
            let escape = confirmation.clone();
            return root
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key == "escape"
                        && event.keystroke.modifiers == gpui::Modifiers::default()
                    {
                        escape.update(cx, |confirming, _| *confirming = false);
                        cx.stop_propagation();
                        window.refresh();
                    }
                })
                .child(shield(
                    &p,
                    true,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::M))
                        .child(
                            PushButton::new("presentation-cancel", t("Cancel"), &p)
                                .selector("presentation-cancel")
                                .on_click(move |_, window, cx| {
                                    confirmation.update(cx, |confirming, _| *confirming = false);
                                    window.refresh();
                                }),
                        )
                        .child(self.reveal_button(&p)),
                ))
                .into_any_element();
        }
        let stop = PushButton::new("presentation-stop", t("End presentation"), &p)
            .kind(ButtonKind::Primary)
            .selector("presentation-stop")
            .on_click(move |_, window, cx| {
                confirmation.update(cx, |confirming, _| *confirming = true);
                window.refresh();
            });
        let Some((id, page)) = page else {
            return root.child(shield(&p, false, stop)).into_any_element();
        };
        page.set_round_visible_clip(true);
        page.set_resting_offset(gpui::Point::default());
        self.natives
            .round(&id, false, Default::default(), window, cx);
        self.drawn_pages.add(&self.natives, Some(&id), Some(&page));
        root.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(px(space::M))
                .py(px(space::M))
                .px(px(space::L))
                .when(
                    crate::scale::points(window.viewport_size().width) >= 500.,
                    |bar| {
                        bar.child(icon(Icon::ScreenShare, icon_size::XL, p.accent))
                            .child(
                                TextRole::SupportingStrong
                                    .apply(div())
                                    .text_color(p.text_secondary)
                                    .child(t("Presentation mode")),
                            )
                    },
                )
                .child(stop),
        )
        .child(
            div()
                .id("presentation-page")
                .debug_selector(|| "presentation-page".into())
                .flex_1()
                .min_h_0()
                .w_full()
                .relative()
                .overflow_hidden()
                .child(page),
        )
        .into_any_element()
    }

    fn reveal_button(&self, p: &Palette) -> PushButton {
        let host = self.host.clone();
        PushButton::new("presentation-reveal", t("Show browser"), p)
            .selector("presentation-reveal")
            .kind(ButtonKind::Primary)
            .on_click(move |_, window, _| {
                host.end_curtain();
                window.refresh();
            })
    }
}

fn shield(p: &Palette, confirming: bool, actions: impl IntoElement) -> AnyElement {
    let (glyph, title, detail) = if confirming {
        (
            Icon::ScreenShare,
            t("Show all browser windows?"),
            t(
                "Stop screen sharing first. Your tabs, bookmarks and other windows will be visible again.",
            ),
        )
    } else {
        (
            Icon::EyeSlash,
            t("Window hidden"),
            t("Presentation mode only shows the page you selected."),
        )
    };
    div()
        .id("presentation-shield")
        .debug_selector(|| "presentation-shield".into())
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(space::L))
        .p(px(space::XL))
        .child(icon(glyph, space::HUGE, p.accent))
        .child(TextRole::Heading.apply(div()).text_center().child(title))
        .child(
            TextRole::Body
                .apply(div())
                .text_color(p.text_secondary)
                .text_center()
                .max_w(px(360.))
                .child(detail),
        )
        .child(div().pt(px(space::M)).child(actions))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fieldkit::WindowTools;
    use crate::tests::support::{Browser, handle_of};
    use gpui::TestAppContext;

    fn protected(browser: &Browser, cx: &mut TestAppContext) {
        for name in [
            "page",
            "sidebar",
            "toolbar-extensions",
            "command-panel",
            "toolbar-navigation",
            "peek-overlay",
        ] {
            assert!(browser.bounds(cx, name).is_none(), "{name}");
        }
        assert_eq!(browser.visual(cx).window_title().as_deref(), Some("Yukon"));
    }

    #[gpui::test]
    fn shield_requires_explicit_confirmation_before_revealing_windows(cx: &mut TestAppContext) {
        let browser = Browser::open_themed(cx);
        browser.host.set_curtain(Curtain::Hidden);
        browser.redraw(cx);
        protected(&browser, cx);
        browser.drawn(cx, "presentation-shield");
        browser.keys(cx, "escape");
        browser.click(cx, "presentation-stop");
        protected(&browser, cx);
        browser.drawn(cx, "presentation-reveal");
        browser.click(cx, "presentation-cancel");
        assert!(browser.bounds(cx, "presentation-reveal").is_none());
        browser.click(cx, "presentation-stop");
        browser.click(cx, "presentation-reveal");
        assert!(browser.bounds(cx, "presentation").is_none());
        assert_eq!(browser.host.curtain(&browser.window), None);
    }

    #[gpui::test]
    fn only_the_presented_native_view_can_receive_page_clicks(cx: &mut TestAppContext) {
        let browser = Browser::open(cx);
        let source = browser.active();
        browser
            .host
            .set_native_views(source.clone(), Some(handle_of(0x6300_0100)), None);
        browser.redraw(cx);
        let navigation = browser.state().tabs[&source].page.nav_seq;
        browser
            .host
            .set_curtain(Curtain::Present(source.clone(), navigation));
        browser.redraw(cx);
        protected(&browser, cx);
        let center = browser.drawn(cx, "presentation-page").center();
        let live = |cx: &TestAppContext| cx.hit_test_native_view(browser.handle.into(), center);
        assert!(live(cx).is_some());
        browser.click(cx, "presentation-stop");
        assert!(live(cx).is_none());
        browser.click(cx, "presentation-cancel");
        assert!(live(cx).is_some());
        let next = browser.new_tab(cx, "https://example.org/private");
        browser
            .host
            .set_native_views(next, Some(handle_of(0x6300_0200)), None);
        browser.redraw(cx);
        protected(&browser, cx);
        browser.drawn(cx, "presentation-shield");
        assert!(live(cx).is_none());
        browser.activate_tab(cx, &source);
        browser.redraw(cx);
        assert!(live(cx).is_some());
        browser
            .host
            .set_native_views(source, Some(handle_of(0x6300_0300)), None);
        browser.redraw(cx);
        assert!(live(cx).is_none());
        browser.drawn(cx, "presentation-shield");
    }

    #[test]
    fn presentation_never_draws_a_replacement_or_internal_page() {
        let mut tab = Tab::new(
            TabId::new("source"),
            WindowId::new("main"),
            ProfileId::default_profile(),
            "https://example.org/",
            1,
        );
        let mode = Curtain::Present(tab.id.clone(), tab.page.nav_seq);
        assert!(matches_page(&tab, &mode));
        assert!(!matches_page(&tab, &Curtain::Hidden));
        assert!(!matches_page(
            &tab,
            &Curtain::Present(TabId::new("other"), tab.page.nav_seq)
        ));
        tab.live.navigation = Some("https://example.org/secret".into());
        assert!(!matches_page(&tab, &mode));
        tab.live.navigation = None;
        tab.url = "yukon://settings".into();
        assert!(!matches_page(&tab, &mode));
        tab.url = "https://example.org/".into();
        tab.page.renew();
        assert!(!matches_page(&tab, &mode));
    }
}
