use std::collections::{HashMap, hash_map::RandomState};
use std::hash::BuildHasher;
use std::sync::Arc;

use futures::lock::Mutex;
use yukon_state::{Action, BrowserState, NewTab, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, valid};
use crate::coordinator::AppCoordinator;
use archive::{Book, owner};
use projects::{Project, list, panel, sources};

mod address;
mod archive;
mod ports;
mod projects;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    disk: Arc<Mutex<()>>,
    keys: HashMap<ProfileId, RandomState>,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.keys.retain(|profile, _| !remove(profile));
}

enum Discovery {
    System,
    #[cfg(test)]
    Fixture(Vec<ports::Listener>),
}

#[derive(Clone)]
struct Session {
    origin: Origin,
    owner: String,
    generation: u64,
    key: RandomState,
    scope: u64,
}

fn stale() -> &'static str {
    t("The local project changed. Refresh and choose it again.")
}

fn unavailable() -> &'static str {
    t("Saved projects are unavailable. Your files were left unchanged.")
}

impl Session {
    fn check(&self, app: &AppCoordinator, state: &BrowserState) -> Result<(), &'static str> {
        if self.generation != app.fieldkit.generation()
            || !valid(state, &self.origin)
            || owner(state, &self.origin.profile).as_ref() != Some(&self.owner)
        {
            return Err(stale());
        }
        Ok(())
    }

    fn verify_tab(
        &self,
        state: &BrowserState,
        tab: &TabId,
        version: u64,
    ) -> Result<(), &'static str> {
        let current = state
            .tab(tab.as_str())
            .and_then(|tab| projects::source(tab, &self.origin, &self.key))
            .is_some_and(|s| s.version == version);
        current.then_some(()).ok_or_else(stale)
    }

    fn open(&self, app: &AppCoordinator, project: &Project) -> Result<(), &'static str> {
        let state = app.shown_state();
        self.check(app, &state)?;
        if state.focus_order.first() != Some(&self.origin.window) {
            return Err(stale());
        }
        let action = if let Some((tab, version)) = &project.tab {
            self.verify_tab(&state, tab, *version)?;
            Action::ActivateTab { tab: tab.clone() }
        } else {
            Action::NewTab {
                window: self.origin.window.clone(),
                tab: NewTab {
                    url: Some(format!("{}/", project.address.site)),
                    require_profile: Some(self.origin.profile.clone()),
                    ..NewTab::default()
                },
            }
        };
        app.dispatch_action(action).map_err(|_| stale())?;
        Ok(())
    }
}

fn selected<'a>(items: &'a [Project], key: &str) -> Result<&'a Project, &'static str> {
    let token = key.parse::<u64>().map_err(|_| stale())?;
    items
        .iter()
        .find(|item| item.token == token)
        .ok_or_else(stale)
}

fn change(
    book: &mut Book,
    items: &[Project],
    action: &str,
    input: &str,
) -> Result<&'static str, &'static str> {
    if let Some(key) = action.strip_prefix("remove:") {
        let id = selected(items, key)?.revision.ok_or_else(stale)?;
        let at = book
            .saved
            .iter()
            .position(|entry| entry.revision == id)
            .ok_or_else(stale)?;
        book.saved.remove(at);
        return Ok(t("Removed from saved projects."));
    }
    let (address, name) = if action == "add" {
        address::input(input).ok_or_else(|| {
            t("Enter a port or a localhost address without a path. You can add a name after a space.")
        })?
    } else if let Some(key) = action.strip_prefix("pin:") {
        let item = selected(items, key)?;
        if item.revision.is_some() {
            return Err(stale());
        }
        (item.address.clone(), "")
    } else {
        return Err(stale());
    };
    if !book.save(&address, name) {
        return Err(t(
            "You have 64 saved projects. Remove one before adding another.",
        ));
    }
    Ok(t("Project saved in this profile."))
}

async fn handle(
    app: &AppCoordinator,
    session: Session,
    action: &str,
    input: &str,
    discover: Discovery,
) -> Result<Panel, &'static str> {
    session.check(app, &app.shown_state())?;
    let owner = session.owner.clone();
    let root = app.config.data_dir.clone();
    let (book, listeners) = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "local-projects",
        move || {
            let book = root.and_then(|path| Book::read(&path, owner).ok());
            let listeners = match discover {
                Discovery::System => crate::platform::localhost::collect(ports::COMMANDS)
                    .and_then(|(user, output)| ports::parse(user, &output)),
                #[cfg(test)]
                Discovery::Fixture(ports) => Some(ports),
            };
            (book, listeners)
        },
    )
    .await
    .map_err(|_| unavailable())?;
    let browser = app.shown_state();
    session.check(app, &browser)?;
    let writable = book.is_some();
    let mut book = book.unwrap_or_else(|| Book::empty(session.owner.clone()));
    let known = listeners.is_some();
    let ports = listeners.as_deref().unwrap_or_default();
    let projects = |book: &Book, browser: &BrowserState| {
        let tabs = sources(browser, &session.origin, &session.key);
        list(book, &tabs, ports, &session.key, session.scope)
    };
    let mut items = projects(&book, &browser);
    let mut page = 0;
    let mut message = if writable {
        t("Enter a port or local address. Optionally add a project name after a space.")
    } else {
        unavailable()
    };
    let mut added = false;
    if let Some(key) = action.strip_prefix("open:") {
        session.open(app, selected(&items, key)?)?;
        return Ok(Panel::default());
    } else if let Some(value) = action.strip_prefix("page:") {
        page = value.parse().map_err(|_| stale())?;
    } else if !action.is_empty() && writable {
        match change(&mut book, &items, action, input) {
            Err(error) => message = error,
            Ok(success) => {
                let root = app.config.data_dir.clone().ok_or_else(unavailable)?;
                let weak = app.weak();
                let request = session.clone();
                let source = action
                    .strip_prefix("pin:")
                    .map(|token| selected(&items, token))
                    .transpose()?
                    .and_then(|item| item.tab.clone());
                let result = crate::counted::prepare_in_background(
                    app.background_executor.get(),
                    "save-local-project",
                    move || {
                        let app = weak.upgrade().ok_or_else(stale)?;
                        let browser = app.shown_state();
                        request.check(&app, &browser)?;
                        if let Some((id, version)) = source {
                            request.verify_tab(&browser, &id, version)?;
                        }
                        book.write(&root).map_err(|_| unavailable())?;
                        Ok::<_, &'static str>(book)
                    },
                )
                .await
                .map_err(|_| unavailable())??;
                let browser = app.shown_state();
                session.check(app, &browser)?;
                items = projects(&result, &browser);
                message = success;
                added = action == "add";
            }
        }
    }
    let mut result = panel(&items, known, writable, message, page);
    result.clear_input = added;
    Ok(result)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    run_with(app, window, profile, action, input, Discovery::System).await
}

async fn run_with(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    action: &str,
    input: &str,
    discover: Discovery,
) -> Panel {
    let state = app.shown_state();
    let (Some(tab), Some(owner)) = (state.active_tab(window.as_str()), owner(&state, profile))
    else {
        return Panel::new(stale());
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !valid(&state, &origin) {
        return Panel::new(stale());
    }
    let (disk, key) = {
        let mut state = app.fieldkit.localhost.lock();
        (
            state.disk.clone(),
            state.keys.entry(profile.clone()).or_default().clone(),
        )
    };
    let generation = app.fieldkit.generation();
    let scope = key.hash_one((&origin.window, &origin.tab, &owner, generation));
    let session = Session {
        origin,
        owner,
        generation,
        key,
        scope,
    };
    let _guard = disk.lock().await;
    handle(app, session, action, input, discover)
        .await
        .unwrap_or_else(|message| {
            let mut panel = Panel::new(message);
            panel.rows.push(
                Row::new(t("Local projects"), "")
                    .section()
                    .button(t("Refresh"), ""),
            );
            panel
        })
}
