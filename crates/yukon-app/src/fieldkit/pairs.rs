use std::collections::hash_map::RandomState;
use std::sync::Arc;

use parking_lot::Mutex;
use yukon_state::BrowserState;
use yukon_ui::i18n::t;

use self::library::{Library, owner};
use self::pair::Pair;
use self::panel::Response;
use self::restore::Plan;
use super::{Origin, Panel, Request, Row, Tool, timeline};
use crate::coordinator::{AppCoordinator, ShellEffect};

mod library;
mod pair;
mod panel;
mod restore;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    disk: Arc<Mutex<()>>,
    salt: RandomState,
}

fn current(state: &BrowserState, origin: &Origin) -> bool {
    super::valid(state, origin)
        && pair::available(state, &origin.window, &origin.profile)
        && !AppCoordinator::private_workspace_locked_in(state, &origin.profile)
}

fn allowed(app: &AppCoordinator, state: &BrowserState, request: &Request, key: &str) -> bool {
    request.tool == Tool::Pairs
        && app.fieldkit.generation() == request.generation
        && !app.holds_windows()
        && !app.curtain_active()
        && current(state, &request.origin)
        && state.tabs[&request.origin.tab].page.nav_seq == request.navigation
        && owner(state, &request.origin.profile).as_deref() == Some(key)
}

fn restore(
    app: &AppCoordinator,
    initial: &BrowserState,
    request: &Request,
    key: &str,
    pair: &Pair,
) -> Result<Panel, &'static str> {
    let origin = &request.origin;
    let plan = Plan::choose(initial, origin, pair).ok_or_else(|| {
        t("The pages are in different windows, part of another layout or unavailable. Your tabs are unchanged.")
    })?;
    let front = |view: &BrowserState| view.focus_order.first() == Some(&origin.window);
    if !front(&app.shown_state()) {
        return Err(t("The pages changed. Your tabs are unchanged."));
    }
    plan.restore_in_store(app.store(), origin, pair, |state| {
        allowed(app, state, request, key) && front(state)
    })
    .map_err(|_| t("The pages changed. Your tabs are unchanged."))?;
    if plan.window != origin.window {
        app.effect(ShellEffect::FocusWindow {
            window: plan.window,
        });
    }
    app.mark_dirty();
    Ok(Panel {
        dismiss: true,
        ..Panel::default()
    })
}

async fn process(app: &AppCoordinator, request: &Request) -> Result<Panel, &'static str> {
    let unavailable = t("Could not access saved pairs.");
    let changed = t("The pages or saved pair changed. Reopen the list and try again.");
    let initial = app.shown_state();
    let key = owner(&initial, &request.origin.profile).ok_or(unavailable)?;
    if !allowed(app, &initial, request, &key) {
        return Err(changed);
    }
    let root = app.config.data_dir.clone().ok_or(unavailable)?;
    let (disk, salt) = {
        let state = app.fieldkit.pairs.lock();
        (state.disk.clone(), state.salt.clone())
    };
    let weak = app.weak();
    let locale = yukon_ui::i18n::active();
    let command = Request {
        navigation: request.navigation,
        origin: request.origin.clone(),
        generation: request.generation,
        tool: request.tool,
        action: request.action.clone(),
        input: request.input.clone(),
    };
    let id = key.clone();
    let (response, blocked) = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "saved-pairs",
        move || {
            let _guard = disk.lock();
            let mut book = Library::read(&root, &id).map_err(|_| unavailable)?;
            let app = weak.upgrade().ok_or(unavailable)?;
            let state = app.store().snapshot();
            if !allowed(&app, &state, &command, &id) {
                return Err(changed);
            }
            let blocked = pair::locked_sites(&state, &command.origin.profile);
            yukon_ui::i18n::with_locale(locale, || {
                let response = panel::handle(&state, &command, &mut book, &salt)?;
                if let Response::Save(message) = response {
                    book.write(&root).map_err(|_| unavailable)?;
                    return Ok((
                        Response::Show(panel::list(
                            &state,
                            &command.origin,
                            &book,
                            &salt,
                            Some(message),
                        )),
                        blocked,
                    ));
                }
                Ok((response, blocked))
            })
        },
    )
    .await
    .map_err(|_| unavailable)??;
    let latest = app.store().snapshot();
    if !allowed(app, &latest, request, &key)
        || pair::locked_sites(&latest, &request.origin.profile) != blocked
    {
        return Err(changed);
    }
    match response {
        Response::Open(pair) => restore(app, &initial, request, &key, &pair),
        Response::Show(panel) => Ok(panel),
        Response::Save(_) => Err(unavailable),
    }
}

pub(super) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    process(app, request).await.unwrap_or_else(|message| {
        let mut panel = Panel::new(message);
        panel
            .rows
            .push(Row::new(t("Saved pairs"), "").button(t("Refresh"), ""));
        panel
    })
}
