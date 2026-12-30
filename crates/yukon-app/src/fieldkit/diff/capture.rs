use std::time::Duration;

use futures::channel::oneshot;
use futures::future::{Either, select};
use yukon_engine::CaptureFrame;
use yukon_state::omnibox::url::host_of;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, TabId};

use super::{AppCoordinator, Error, Origin, shot, timeline, valid};

pub(super) fn target(
    app: &AppCoordinator,
    state: &BrowserState,
    origin: &Origin,
    tab: &Tab,
) -> Option<u64> {
    if tab.live.security == SecurityState::Dangerous || !timeline::eligible(&tab.url) {
        return None;
    }
    shot::target(app, state, origin, tab)
}

pub(super) struct Flight<'a> {
    origin: &'a Origin,
    tab: TabId,
    key: u64,
    activated: i64,
    home_navigation: u64,
}

impl<'a> Flight<'a> {
    pub(super) fn start(app: &AppCoordinator, origin: &'a Origin, key: u64) -> Option<Self> {
        let state = app.shown_state();
        let window = &origin.window;
        if !valid(&state, origin)
            || state.focus_order.first() != Some(window)
            || app.background_executor.get().is_none()
            || app.is_shutting_down()
            || app.capture_shown_in(window).is_some()
        {
            return None;
        }
        let source = state
            .view_tabs(window.as_str(), Some(&origin.profile))
            .into_iter()
            .find(|t| target(app, &state, origin, t) == Some(key))?;
        if !shot::ready(app, source) {
            return None;
        }
        let tab = source.id.clone();
        let home_navigation = state.tab(origin.tab.as_str())?.page.nav_seq;
        app.dispatch_quietly_if(Action::ActivateTab { tab: tab.clone() }, |live| {
            valid(live, origin)
                && live.focus_order.first() == Some(window)
                && live
                    .tab(tab.as_str())
                    .is_some_and(|page| std::sync::Arc::ptr_eq(page, source))
        })?;
        let activated = app
            .shown_state()
            .active_tab(window.as_str())?
            .last_active_at;
        Some(Self {
            origin,
            tab,
            key,
            activated,
            home_navigation,
        })
    }

    fn selected(&self, state: &BrowserState) -> bool {
        let origin = self.origin;
        state.window(origin.window.as_str()).is_some_and(|window| {
            window.profile_id == origin.profile && window.kind == WindowKind::Main
        }) && state.active_tab(origin.window.as_str()).is_some_and(|tab| {
            tab.id == self.tab
                && tab.last_active_at == self.activated
                && tab.profile_id == origin.profile
                && !tab.is_incognito()
        }) && state.tab(origin.tab.as_str()).is_some_and(|tab| {
            tab.window_id == origin.window
                && tab.profile_id == origin.profile
                && !tab.is_incognito()
                && tab.shows_new_tab()
                && tab.page.nav_seq == self.home_navigation
        })
    }

    pub(super) fn current(&self, app: &AppCoordinator) -> bool {
        let state = app.shown_state();
        !app.is_shutting_down()
            && app.capture_shown_in(&self.origin.window).is_none()
            && state.focus_order.first() == Some(&self.origin.window)
            && self.selected(&state)
            && state.tab(self.tab.as_str()).is_some_and(|tab| {
                target(app, &state, self.origin, tab) == Some(self.key) && shot::ready(app, tab)
            })
    }

    pub(super) fn restore(&self, app: &AppCoordinator) -> bool {
        let state = app.shown_state();
        if state.focus_order.first() != Some(&self.origin.window) || !self.selected(&state) {
            return false;
        }
        app.dispatch_quietly_if(
            Action::ActivateTab {
                tab: self.origin.tab.clone(),
            },
            |live| live.focus_order.first() == Some(&self.origin.window) && self.selected(live),
        )
        .is_some()
    }

    pub(super) async fn take(
        &self,
        app: &AppCoordinator,
    ) -> Result<(TabId, String, CaptureFrame), Error> {
        let window = &self.origin.window;
        let executor = app.background_executor.get().ok_or(Error::Failed)?;
        if !app.page_presented_in(window, &self.tab) {
            let (id, ready) = app
                .bridge
                .lock()
                .leaving_pages
                .await_page(window, &self.tab);
            let timer = executor.timer(Duration::from_millis(1500));
            if !matches!(
                select(ready, std::pin::pin!(timer)).await,
                Either::Left((Ok(()), _))
            ) {
                app.bridge.lock().leaving_pages.forget_page(window, id);
                return Err(Error::Failed);
            }
        }
        if !self.current(app) || !app.page_presented_in(window, &self.tab) {
            return Err(Error::Changed);
        }
        let engine = app.engine().ok_or(Error::Failed)?;
        let tab = app.engine_tab(&self.tab).ok_or(Error::Changed)?;
        let reply = engine.capture_frame(tab);
        let (send, receive) = oneshot::channel();
        app.spawn(async move {
            let frame = reply.await.ok().flatten();
            if let Some(frame) = &frame {
                engine.release_capture(frame.frame);
            }
            let _ = send.send(frame);
        });
        let deadline = executor.timer(Duration::from_millis(2500));
        let frame = match select(receive, std::pin::pin!(deadline)).await {
            Either::Left((Ok(Some(frame)), _)) if frame.frame != 0 => frame,
            _ => return Err(Error::Failed),
        };
        if !self.current(app) || !app.page_presented_in(window, &self.tab) {
            return Err(Error::Changed);
        }
        let state = app.shown_state();
        let tab = state.tab(self.tab.as_str()).ok_or(Error::Changed)?;
        Ok((tab.id.clone(), host_of(&tab.url), frame))
    }
}
