use super::{Origin, Panel, Row, Tool, valid};
use crate::coordinator::AppCoordinator;
use catalog::Book;
pub(super) use route::allowed_path;
use route::{Page, Slot};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use uuid::Uuid;
use yukon_state::{Action, BrowserState, ProfileId, WindowId};
use yukon_ui::i18n::t;

mod catalog;
mod panel;
mod route;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow;

#[derive(Default)]
pub(super) struct State {
    disk: Arc<futures::lock::Mutex<()>>,
    tokens: RandomState,
    pending: HashMap<WindowId, Permit>,
}

struct Permit {
    nonce: Uuid,
    profile: ProfileId,
    generation: u64,
    tab: yukon_state::TabId,
    source: u64,
    revision: Uuid,
    slot: Slot,
    destination: u64,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.pending.retain(|_, permit| !remove(&permit.profile));
}

fn stale() -> &'static str {
    t("The tab or project changed. Choose a tab again.")
}

fn owner(state: &BrowserState, origin: &Origin) -> Option<String> {
    if !valid(state, origin) || origin.profile.as_str().is_empty() {
        return None;
    }
    let created = state.profiles.get(&origin.profile)?.created_at;
    Some(format!(
        "{:x}",
        Sha256::digest(format!("{created}/{}", origin.profile))
    ))
}

fn fingerprint(
    app: &AppCoordinator,
    state: &BrowserState,
    page: &Page,
    target: &str,
    tokens: &RandomState,
) -> Option<u64> {
    use yukon_state::engines::{page_engine_of, typed_navigation_engine};
    use yukon_state::model::PageEngine;
    let tab = state.tab(page.tab.as_str())?;
    let engine = page_engine_of(state, tab);
    if typed_navigation_engine(state, tab, target) != engine {
        return None;
    }
    let document = app.bridge.lock().readers.document(&tab.id);
    if engine == PageEngine::Webkit {
        let url = crate::webkit::services::page_url(&tab.id)?;
        return (url == tab.url && !crate::webkit::services::page_loading(&tab.id))
            .then(|| tokens.hash_one((target, document)));
    }
    let engine = app.engine()?;
    let id = app.engine_tab(&tab.id)?;
    let owner = app.engine_profile(&tab.profile_id)?;
    let profile = engine.profile_info(owner).ok()?;
    let info = engine.tab_info(id).ok()?;
    if profile.destroyed
        || profile.off_the_record
        || info.profile != Some(owner)
        || info.closed
        || info.discarded
        || info.frozen
        || info.loading
        || info.url != tab.url
        || (!info.committed_url.is_empty() && info.committed_url != tab.url)
    {
        return None;
    }
    Some(tokens.hash_one((target, document, owner, id, info.committed_document_count)))
}

fn respond(
    app: &AppCoordinator,
    origin: &Origin,
    generation: u64,
    book: &Book,
    action: &str,
    feedback: Option<(&str, &'static str)>,
) -> Result<Panel, &'static str> {
    let browser = app.shown_state();
    let mut state = app.fieldkit.environments.lock();
    state
        .pending
        .retain(|window, _| browser.window(window.as_str()).is_some());
    let permit = state.pending.remove(&origin.window);
    let tokens = state.tokens.clone();
    drop(state);
    if app.fieldkit.generation() != generation
        || owner(&browser, origin).as_deref() != Some(&book.owner)
    {
        return Err(stale());
    }
    let tabs = browser.view_tabs(origin.window.as_str(), Some(&origin.profile));
    if let Some(key) = action.strip_prefix("open:") {
        let permit = permit
            .filter(|p| {
                p.nonce.to_string() == key
                    && p.generation == generation
                    && p.profile == origin.profile
            })
            .ok_or_else(stale)?;
        let project = book
            .projects
            .iter()
            .find(|p| p.revision == permit.revision)
            .ok_or_else(stale)?;
        let page = tabs
            .into_iter()
            .enumerate()
            .find(|(_, tab)| tab.id == permit.tab)
            .and_then(|(position, tab)| Page::from(tab, origin, &tokens, position + 1))
            .filter(|page| page.token == permit.source)
            .ok_or_else(stale)?;
        let target = page
            .target(project, permit.slot)
            .filter(|url| {
                fingerprint(app, &browser, &page, url, &tokens) == Some(permit.destination)
            })
            .ok_or_else(stale)?;
        if browser.focus_order.first() != Some(&origin.window) {
            return Err(stale());
        }
        app.dispatch_action(Action::Navigate {
            tab: page.tab.clone(),
            input: target,
        })
        .map_err(|_| stale())?;
        app.dispatch_action(Action::ActivateTab { tab: page.tab })
            .map_err(|_| stale())?;
        return Ok(Panel::new(t("Opening the selected environment…")));
    }
    let mut pages: Vec<_> = tabs
        .into_iter()
        .enumerate()
        .filter_map(|(position, tab)| Page::from(tab, origin, &tokens, position + 1))
        .collect();
    pages.sort_by_key(|page| std::cmp::Reverse(browser.tabs[&page.tab].last_active_at));
    if let Some((input, message)) = feedback {
        return panel::retry(book, &pages, action, input, message);
    }
    let parts = action.split(':').collect::<Vec<_>>();
    if let ["review", id, source, slot] = parts.as_slice() {
        let project = book.project(id).ok_or_else(stale)?;
        let source = source.parse::<u64>().map_err(|_| stale())?;
        let page = pages
            .iter()
            .find(|page| page.token == source)
            .ok_or_else(stale)?;
        let slot = Slot::from_id(slot).ok_or_else(stale)?;
        let target = page.target(project, slot).ok_or_else(stale)?;
        let nonce = Uuid::new_v4();
        let permit = Permit {
            nonce,
            profile: origin.profile.clone(),
            generation,
            tab: page.tab.clone(),
            source,
            revision: project.revision,
            slot,
            destination: fingerprint(app, &browser, page, &target, &tokens).ok_or_else(stale)?,
        };
        app.fieldkit
            .environments
            .lock()
            .pending
            .insert(origin.window.clone(), permit);
        return Ok(panel::review(project, page, slot, &target, nonce));
    }
    panel::show(book, &pages, &parts)
}

async fn process(
    app: &AppCoordinator,
    origin: Origin,
    action: &str,
    input: &str,
) -> Result<Panel, &'static str> {
    let unavailable = t("Could not access this profile’s environment settings.");
    let generation = app.fieldkit.generation();
    let key = owner(&app.shown_state(), &origin).ok_or_else(stale)?;
    let root = app.config.data_dir.clone().ok_or(unavailable)?;
    let disk = app.fieldkit.environments.lock().disk.clone();
    let _guard = disk.lock().await;
    let weak = app.weak();
    let check = origin.clone();
    let command = action.to_owned();
    let value = input.to_owned();
    let locale = yukon_ui::i18n::active();
    let (book, redirect) = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "environments",
        move || {
            let mut book = Book::read(&root, key).map_err(|_| unavailable)?;
            let redirect = yukon_ui::i18n::with_locale(locale, || book.apply(&command, &value));
            if let Ok(Some(_)) = &redirect {
                let app = weak.upgrade().ok_or(unavailable)?;
                if app.fieldkit.generation() != generation
                    || owner(&app.shown_state(), &check).as_deref() != Some(&book.owner)
                {
                    return Err(unavailable);
                }
                book.write(&root).map_err(|_| unavailable)?;
            }
            Ok((book, redirect))
        },
    )
    .await
    .unwrap_or(Err(unavailable))?;
    let (next, feedback) = match &redirect {
        Ok(next) => (next.as_deref().unwrap_or(action), None),
        Err(message) => (action, Some((input, *message))),
    };
    respond(app, &origin, generation, &book, next, feedback)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    let browser = app.shown_state();
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return Panel::new(stale());
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    process(app, origin, action, input)
        .await
        .unwrap_or_else(|message| panel::failure(action, message))
}
