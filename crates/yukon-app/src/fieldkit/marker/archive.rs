use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_state::{BrowserState, ProfileId};
use yukon_ui::i18n::t;

use super::super::timeline;
use crate::coordinator::AppCoordinator;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL: usize = 512;
const MAX_PAGE: usize = 64;

#[derive(Clone, Eq, PartialEq, Hash)]
pub(super) struct Owner {
    pub profile: ProfileId,
    pub created: i64,
}

impl Owner {
    pub fn from(state: &BrowserState, profile: &ProfileId) -> Option<Self> {
        if profile.is_incognito() || profile.as_str().is_empty() {
            return None;
        }
        let created = state.profile(profile.as_str())?.created_at;
        Some(Self {
            profile: profile.clone(),
            created,
        })
    }

    pub fn current(&self, app: &AppCoordinator) -> bool {
        Self::from(&app.store.snapshot(), &self.profile).as_ref() == Some(self)
    }

    pub fn key(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(format!("{}/{}", self.created, self.profile))
        )
    }
}

pub(super) fn allowed(url: &str) -> bool {
    if !timeline::eligible(url) {
        return false;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if parsed
        .query_pairs()
        .any(|(key, value)| key.contains(['%', ';']) || value.contains(['?', '#', '&', ';', '=']))
    {
        return false;
    }
    let Some(mut parts) = parsed.path_segments() else {
        return false;
    };
    parts.all(|part| {
        if !part.contains('%') {
            return true;
        }
        let encoded = format!("p={part}");
        url::form_urlencoded::parse(encoded.as_bytes()).all(|(_, decoded)| {
            !decoded.contains(['%', '?', '#', ';', '='])
                && timeline::eligible(&format!(
                    "https://example.org/{}",
                    decoded.replace(' ', "%20")
                ))
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Color {
    Yellow,
    Green,
    Blue,
    Pink,
}

#[derive(Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Anchor {
    pub text: String,
    left: u32,
    right: u32,
    scope: Option<u32>,
    order: usize,
    count: usize,
}

impl Anchor {
    pub fn valid(&self) -> bool {
        self.order < self.count
            && self.count <= 2048
            && !self.text.trim().is_empty()
            && self.text.encode_utf16().count() <= 1024
            && !self.text.chars().any(|c| {
                (c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
                    || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mark {
    pub id: Uuid,
    pub url: String,
    pub color: Color,
    pub anchor: Anchor,
}

pub(super) enum Change {
    Save(Mark),
    Recolor(Uuid, Color),
    Delete(Uuid),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Library {
    version: u8,
    owner: String,
    pub marks: Vec<Mark>,
}

impl Library {
    pub fn find(&self, id: Uuid) -> Option<&Mark> {
        self.marks.iter().find(|mark| mark.id == id)
    }

    fn validate(&self, owner: &str) -> io::Result<()> {
        if self.version != 1 || self.owner != owner || self.marks.len() > MAX_TOTAL {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut ids = HashSet::new();
        let mut counts = HashMap::new();
        for mark in &self.marks {
            let count = counts.entry(&mark.url).or_insert(0);
            *count += 1;
            if *count > MAX_PAGE
                || !ids.insert(mark.id)
                || !allowed(&mark.url)
                || !mark.anchor.valid()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(())
    }

    fn apply(&mut self, change: Change) -> io::Result<()> {
        match change {
            Change::Save(mut mark) => {
                if let Some(i) = self
                    .marks
                    .iter()
                    .position(|old| old.url == mark.url && old.anchor == mark.anchor)
                {
                    mark.id = self.marks.remove(i).id;
                }
                if self.marks.len() >= MAX_TOTAL
                    || self.marks.iter().filter(|old| old.url == mark.url).count() >= MAX_PAGE
                {
                    return Err(io::ErrorKind::StorageFull.into());
                }
                self.marks.insert(0, mark);
            }
            Change::Recolor(id, color) => {
                let mark = self
                    .marks
                    .iter_mut()
                    .find(|mark| mark.id == id)
                    .ok_or(io::ErrorKind::NotFound)?;
                mark.color = color;
            }
            Change::Delete(id) => {
                let index = self
                    .marks
                    .iter()
                    .position(|mark| mark.id == id)
                    .ok_or(io::ErrorKind::NotFound)?;
                self.marks.remove(index);
            }
        }
        Ok(())
    }
}

pub(super) fn access(root: &Path, owner: &Owner, change: Option<Change>) -> io::Result<Library> {
    if owner.profile.is_incognito() || owner.profile.as_str().is_empty() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let key = owner.key();
    let name = format!("{key}.json");
    let root = Folder::open(root)?;
    let bytes = root.read_path_bounded(&format!("Highlights/{name}"), MAX_BYTES)?;
    let mut library = match bytes {
        Some(bytes) => {
            serde_json::from_slice::<Library>(&bytes).map_err(|_| io::ErrorKind::InvalidData)?
        }
        None => Library {
            version: 1,
            owner: key.clone(),
            marks: Vec::new(),
        },
    };
    library.validate(&key)?;
    if let Some(change) = change {
        library.apply(change)?;
        library.validate(&key)?;
        let bytes = serde_json::to_vec(&library)?;
        if bytes.len() > MAX_BYTES {
            return Err(io::ErrorKind::StorageFull.into());
        }
        root.create_folder("Highlights")?;
        root.folder_at("Highlights")?.replace(&name, &bytes)?;
    }
    Ok(library)
}

pub(super) async fn library(
    app: &AppCoordinator,
    owner: &Owner,
    change: Option<Change>,
) -> Result<Arc<Library>, &'static str> {
    let unavailable = t("Could not access saved highlights.");
    let root = app.config.data_dir.clone().ok_or(unavailable)?;
    let gate = app.fieldkit.marker.lock().disk.clone();
    let _guard = gate.lock().await;
    if !owner.current(app) {
        return Err(unavailable);
    }
    if change.is_none()
        && let Some(library) = app.fieldkit.marker.lock().books.get(owner)
    {
        return Ok(library.clone());
    }
    let identity = owner.clone();
    let book = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "highlights",
        move || access(&root, &identity, change),
    )
    .await
    .map_err(|_| unavailable)?
    .map_err(|error| match error.kind() {
        io::ErrorKind::StorageFull => t("Delete an older highlight or free up disk space."),
        io::ErrorKind::NotFound => t("This highlight no longer exists."),
        _ => unavailable,
    })?;
    if !owner.current(app) {
        return Err(unavailable);
    }
    let book = Arc::new(book);
    app.fieldkit
        .marker
        .lock()
        .books
        .insert(owner.clone(), book.clone());
    Ok(book)
}
