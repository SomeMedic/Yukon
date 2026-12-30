use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::Arc;

use yukon_state::WindowId;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_ui::fieldkit::Curtain;
use yukon_ui::i18n::t;

use super::{Origin, Panel, Request, Row, safe_url, valid};
use crate::coordinator::AppCoordinator;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    tokens: Arc<RandomState>,
    session: Option<Session>,
}

#[derive(Clone)]
struct Session {
    origin: Origin,
    token: u64,
}

pub(super) fn eligible(tab: &Tab) -> bool {
    tab.page.has_page()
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
            SecurityState::Dangerous | SecurityState::Internal
        )
        && safe_url(&tab.url)
}

fn document(app: &AppCoordinator, origin: &Origin, tokens: &RandomState) -> Option<(u64, u64)> {
    let state = app.store().snapshot();
    if !valid(&state, origin)
        || state.shown_peek(origin.window.as_str()).is_some()
        || state.split_of(origin.tab.as_str()).is_some()
        || AppCoordinator::private_tab_locked_in(&state, &origin.tab)
    {
        return None;
    }
    let tab = state.tabs.get(&origin.tab)?;
    if tab.window_id != origin.window || !eligible(tab) {
        return None;
    }
    let owner = app.engine_profile(&origin.profile)?;
    let target = app.engine_tab(&origin.tab)?;
    let engine = app.engine()?;
    let profile = engine.profile_info(owner).ok()?;
    let info = engine.tab_info(target).ok()?;
    if profile.off_the_record
        || profile.destroyed
        || info.profile != Some(owner)
        || info.closed
        || info.discarded
        || info.frozen
        || info.loading
        || info.url != tab.url
        || info.committed_url != tab.url
    {
        return None;
    }
    let token = tokens.hash_one((
        &origin.window,
        &origin.profile,
        &origin.tab,
        tab.profile_generation,
        tab.page.nav_seq,
        &tab.url,
        owner,
        target,
        info.committed_document_count,
        app.bridge.lock().readers.document(&tab.id),
    ));
    Some((token, tab.page.nav_seq))
}

pub(super) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    let origin = &request.origin;
    let state = app.shown_state();
    let changed = || Panel::new(t("Reopen this tool from the compass."));
    if !valid(&state, origin)
        || request.generation != app.fieldkit.generation()
        || state.focus_order.first() != Some(&origin.window)
        || app.curtain_active()
    {
        return changed();
    }
    let tokens = app.fieldkit.curtain.lock().tokens.clone();
    let Some((token, navigation)) = document(app, origin, &tokens) else {
        return Panel::new(t("Open a single, fully loaded web page to present it."));
    };
    if request.navigation != navigation {
        return changed();
    }
    let action = format!("present:{token}");
    if request.action.is_empty() {
        let Ok(url) = url::Url::parse(&state.tabs[&origin.tab].url) else {
            return changed();
        };
        let site = &url[url::Position::BeforeHost..url::Position::AfterPort];
        let mut panel = Panel::new(t(
            "Yukon hides its controls and covers other browser windows. Everything on this page stays visible.",
        ));
        panel.rows.push(
            Row::new(site, t("Start screen sharing separately."))
                .button(t("Present this tab"), action),
        );
        return panel;
    }
    if request.action != action {
        return changed();
    }
    {
        let mut curtain = app.fieldkit.curtain.lock();
        if curtain.session.is_some() || !Arc::ptr_eq(&curtain.tokens, &tokens) {
            return changed();
        }
        curtain.session = Some(Session {
            origin: origin.clone(),
            token,
        });
    }
    app.refresh_curtain();
    Panel {
        dismiss: true,
        ..Panel::default()
    }
}

impl AppCoordinator {
    pub(crate) fn curtain_active(&self) -> bool {
        self.fieldkit.curtain.lock().session.is_some()
    }

    pub(crate) fn curtain(&self, window: &WindowId) -> Option<Curtain> {
        let (session, tokens) = {
            let curtain = self.fieldkit.curtain.lock();
            (curtain.session.clone()?, curtain.tokens.clone())
        };
        if session.origin.window == *window
            && let Some((token, navigation)) = document(self, &session.origin, &tokens)
            && token == session.token
        {
            return Some(Curtain::Present(session.origin.tab, navigation));
        }
        Some(Curtain::Hidden)
    }

    pub(crate) fn end_curtain(&self) {
        {
            let mut curtain = self.fieldkit.curtain.lock();
            if curtain.session.is_none() {
                return;
            }
            *curtain = State::default();
        }
        self.refresh_curtain();
        super::start_snooze(self);
    }

    fn refresh_curtain(&self) {
        self.note_menu_change();
        for window in self.shown_state().window_order.iter() {
            self.touch(window.clone());
        }
        self.wake();
    }
}
