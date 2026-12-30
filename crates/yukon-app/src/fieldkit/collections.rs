use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::Confirmation;
use yukon_ui::i18n::t;

use super::{Origin, Panel, Request, Row, notes, safe_url, spatial, timeline};
use crate::coordinator::AppCoordinator;
use archive::{Collection, Library};
use pages::{Choices, Pick};
use panel::Format;

mod archive;
mod pages;
mod panel;
#[cfg(test)]
mod tests;

type Slot = Arc<Mutex<HashMap<WindowId, Draft>>>;

#[derive(Default)]
pub(super) struct State {
    owners: HashMap<ProfileId, (String, Slot)>,
}

struct Draft {
    origin: TabId,
    navigation: u64,
    stamp: Uuid,
    name: String,
    picks: Vec<Pick>,
    saved: Option<Uuid>,
    preview: Option<(Format, String)>,
    page: usize,
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn owner(state: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return None;
    }
    let created = state.profiles.get(profile)?.created_at;
    Some(digest(&format!("{created}/{profile}")))
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.owners.retain(|profile, _| !remove(profile));
}

impl State {
    fn slot(&mut self, profile: &ProfileId, key: &str) -> Slot {
        let entry = self.owners.entry(profile.clone()).or_default();
        if entry.0 != key {
            *entry = (key.to_owned(), Slot::default());
        }
        entry.1.clone()
    }
}

fn changed() -> &'static str {
    t("The collection or its sources changed. Review the selection and preview again.")
}

fn unavailable() -> &'static str {
    t("Could not access collections. Existing files were left unchanged.")
}

fn retry(message: &str) -> Panel {
    let mut panel = Panel::new(message);
    panel.rows.push(Row::new("", "").button(t("Refresh"), ""));
    panel
}

impl Draft {
    fn new(request: &Request) -> Self {
        Self {
            origin: request.origin.tab.clone(),
            navigation: request.navigation,
            stamp: Uuid::new_v4(),
            name: String::new(),
            picks: Vec::new(),
            saved: None,
            preview: None,
            page: 0,
        }
    }

    fn load(&mut self, collection: &Collection) {
        self.name = collection.name.clone();
        self.saved = Some(collection.revision);
        self.page = 0;
        self.picks = collection
            .items
            .iter()
            .map(|item| Pick {
                item: item.clone(),
                source: None,
            })
            .collect();
    }

    fn save(&mut self, library: &mut Library, root: &Path) -> Result<&'static str, &'static str> {
        if self.picks.is_empty() {
            return Ok(t("Select at least one page or note."));
        }
        if self.name.is_empty() || pages::label(&self.name, 96) != self.name {
            return Ok(t("Enter a collection name of up to 96 characters."));
        }
        if let Some(revision) = self.saved {
            let at = library
                .collections
                .iter()
                .position(|c| c.revision == revision)
                .ok_or_else(changed)?;
            library.collections.remove(at);
        } else if library.collections.len() >= archive::MAX_SAVED {
            return Ok(t("You have 128 collections. Delete an older one first."));
        }
        library.collections.insert(
            0,
            Collection {
                revision: Uuid::new_v4(),
                name: self.name.clone(),
                items: self.picks.iter().map(|p| p.item.clone()).collect(),
            },
        );
        library.write(root).map_err(|_| unavailable())?;
        self.load(&library.collections[0]);
        Ok(t("Collection saved on this device."))
    }

    fn change(
        &mut self,
        request: &Request,
        choices: &Choices,
        library: &mut Library,
        root: &Path,
        confirmed: bool,
    ) -> Result<(&'static str, Option<String>), &'static str> {
        let old = changed();
        let limit = t("A collection can hold up to 256 items and 128 KB of text.");
        if request.action.is_empty() {
            if !archive::fits(choices.selected.iter().map(|p| &p.item)) {
                return Ok((limit, None));
            }
            self.picks = choices.selected.clone();
            return Ok(("", None));
        }
        let parts = request.action.split(':').collect::<Vec<_>>();
        let [verb, stamp, args @ ..] = parts.as_slice() else {
            return Err(old);
        };
        if self.origin != request.origin.tab
            || self.navigation != request.navigation
            || Uuid::parse_str(stamp).ok() != Some(self.stamp)
        {
            return Err(old);
        }
        self.stamp = Uuid::new_v4();
        let preview = self.preview.take();
        if self
            .saved
            .is_some_and(|id| !library.visible(&choices.blocked).any(|c| c.revision == id))
        {
            return Err(old);
        }
        let count = self.picks.len();
        self.picks.retain(|p| choices.current(p));
        if self.picks.len() != count {
            return Ok((old, None));
        }
        if let Some((format, text)) = preview {
            return match (*verb, args) {
                ("edit", []) => Ok(("", None)),
                ("copy", []) if panel::render(&self.picks, format).as_ref() == Some(&text) => {
                    Ok((t("Copied the previewed text."), Some(text)))
                }
                _ => Err(old),
            };
        }
        self.name = request.input.trim().to_owned();
        let message = match (*verb, args) {
            ("new", []) => {
                *self = Self::new(request);
                ""
            }
            ("add", [key]) => {
                let pick = choices
                    .available
                    .iter()
                    .find(|p| p.source.as_deref() == Some(*key))
                    .ok_or(old)?;
                if self
                    .picks
                    .iter()
                    .any(|entry| entry.item.key() == pick.item.key())
                {
                    return Err(old);
                }
                if !archive::fits(self.picks.iter().chain([pick]).map(|pick| &pick.item)) {
                    return Ok((limit, None));
                }
                self.picks.push(pick.clone());
                ""
            }
            ("remove", [index]) => {
                let at = index
                    .parse()
                    .ok()
                    .filter(|i: &usize| *i < self.picks.len())
                    .ok_or(old)?;
                self.picks.remove(at);
                ""
            }
            ("page", [index]) => {
                self.page = index.parse().map_err(|_| old)?;
                ""
            }
            ("links" | "markdown", []) => {
                let format = if *verb == "links" {
                    Format::Links
                } else {
                    Format::Markdown
                };
                let text = panel::render(&self.picks, format).ok_or(old)?;
                self.preview = Some((format, text));
                ""
            }
            ("save", []) => self.save(library, root)?,
            ("open" | "delete", [id]) => {
                let id = Uuid::parse_str(id).map_err(|_| old)?;
                let collection = library
                    .visible(&choices.blocked)
                    .find(|c| c.revision == id)
                    .ok_or(old)?;
                if *verb == "open" {
                    self.load(collection);
                    ""
                } else if confirmed {
                    library.collections.retain(|entry| entry.revision != id);
                    library.write(root).map_err(|_| unavailable())?;
                    if self.saved == Some(id) {
                        *self = Self::new(request);
                    }
                    t("Collection deleted.")
                } else {
                    ""
                }
            }
            _ => return Err(old),
        };
        Ok((message, None))
    }
}

fn handle(
    app: &AppCoordinator,
    request: &Request,
    root: &Path,
    key: &str,
    slot: &Slot,
    confirmed: bool,
) -> Result<Panel, &'static str> {
    let origin = &request.origin;
    let profile = &origin.profile;
    let mut sessions = slot.lock();
    let mut library = Library::read(root, key.to_owned()).map_err(|_| unavailable())?;
    let notes = notes::summaries(root, &app.shown_state(), profile).map_err(|_| unavailable())?;
    let revision = app.store().snapshot();
    let state = app.shown_state();
    if !app.accepts_tool(request) || owner(&state, profile).as_deref() != Some(key) {
        return Err(changed());
    }
    let choices = Choices::gather(&state, origin, notes).ok_or_else(changed)?;
    sessions.retain(|window, _| state.windows.contains_key(window));
    if request.action.is_empty() {
        sessions.insert(origin.window.clone(), Draft::new(request));
    }
    let draft = sessions.get_mut(&origin.window).ok_or_else(changed)?;
    let (message, copy) = draft.change(request, &choices, &mut library, root, confirmed)?;
    if let Some(text) = copy {
        if !app.accepts_tool(request) || !Arc::ptr_eq(&revision, &app.store().snapshot()) {
            return Err(changed());
        }
        app.copy_text(text);
    }
    Ok(draft.panel(&choices, &library, message))
}

pub(super) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    if !app.accepts_tool(request) {
        return retry(changed());
    }
    let profile = &request.origin.profile;
    let (Some(key), Some(root)) = (
        owner(&app.shown_state(), profile),
        app.config.data_dir.clone(),
    ) else {
        return retry(unavailable());
    };
    let confirmed = if request.action.starts_with("delete:") {
        app.ask_in_window(&request.origin.window, Confirmation {
            title: t("Delete this collection?").to_owned(),
            message: t("The saved links and note copies will be removed. Tabs and original notes will stay.").to_owned(),
            confirm: t("Delete collection").to_owned(),
            destructive: true,
        }).await.unwrap_or(false)
    } else {
        false
    };
    if !app.accepts_tool(request) {
        return retry(changed());
    }
    let slot = app.fieldkit.collections.lock().slot(profile, &key);
    let command = Request {
        origin: request.origin.clone(),
        navigation: request.navigation,
        generation: request.generation,
        tool: request.tool,
        action: request.action.clone(),
        input: request.input.clone(),
    };
    let weak = app.weak();
    let locale = yukon_ui::i18n::active();
    let result = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "collections",
        move || {
            let app = weak.upgrade().ok_or_else(unavailable)?;
            yukon_ui::i18n::with_locale(locale, || {
                handle(&app, &command, &root, &key, &slot, confirmed)
            })
        },
    )
    .await;
    if !app.accepts_tool(request) {
        return retry(changed());
    }
    result
        .unwrap_or_else(|_| Err(unavailable()))
        .unwrap_or_else(retry)
}
