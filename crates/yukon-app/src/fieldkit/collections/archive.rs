use super::pages::{Entry, label};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::path::Path;
use uuid::Uuid;
use yukon_fs::beneath::Folder;

pub(super) const MAX_SAVED: usize = 128;
const MAX_ARCHIVE: usize = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Collection {
    pub revision: Uuid,
    pub name: String,
    pub items: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Library {
    version: u8,
    owner: String,
    pub collections: Vec<Collection>,
}

pub(super) fn fits<'a>(items: impl Iterator<Item = &'a Entry>) -> bool {
    let mut total = 0;
    for (index, item) in items.enumerate() {
        total += match item {
            Entry::Page { url, title } => url.len() + title.len(),
            Entry::Note { site, text } => site.len() + text.len(),
        };
        if index >= 256 || total > 128 * 1024 {
            return false;
        }
    }
    true
}

impl Collection {
    fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        !self.name.is_empty()
            && label(&self.name, 96) == self.name
            && !self.items.is_empty()
            && fits(self.items.iter())
            && self
                .items
                .iter()
                .all(|item| item.valid() && keys.insert(item.key()))
    }
}

fn valid_key(owner: &str) -> bool {
    owner.len() == 64 && owner.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Library {
    fn check(&self) -> io::Result<()> {
        let mut seen = HashSet::new();
        if self.version != 1
            || !valid_key(&self.owner)
            || self.collections.len() > MAX_SAVED
            || self
                .collections
                .iter()
                .any(|entry| !seen.insert(entry.revision) || !entry.valid())
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub fn read(root: &Path, owner: String) -> io::Result<Self> {
        if !valid_key(&owner) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let root = Folder::open(root)?;
        let Some(bytes) =
            root.read_path_bounded(&format!("Collections/{owner}.json"), MAX_ARCHIVE)?
        else {
            return Ok(Self {
                version: 1,
                owner,
                collections: Vec::new(),
            });
        };
        let library: Self = serde_json::from_slice(&bytes)?;
        if library.owner != owner {
            return Err(ErrorKind::PermissionDenied.into());
        }
        library.check()?;
        Ok(library)
    }

    pub fn write(&self, root: &Path) -> io::Result<()> {
        self.check()?;
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_ARCHIVE {
            return Err(ErrorKind::FileTooLarge.into());
        }
        let root = Folder::open(root)?;
        root.create_folder("Collections")?;
        root.folder_at("Collections")?
            .replace(&format!("{}.json", self.owner), &bytes)
    }

    pub fn visible(&self, blocked: &HashSet<String>) -> impl Iterator<Item = &Collection> {
        self.collections.iter().filter(move |entry| {
            entry
                .items
                .iter()
                .all(|item| !blocked.contains(&item.site()))
        })
    }
}
