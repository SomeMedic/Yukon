use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::path::Path;
use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_state::{BrowserState, ProfileId};

use super::address::{Address, label_ok};

pub(super) const MAX_SAVED: usize = 64;
const MAX_BYTES: usize = 64 * 1024;
const FOLDER: &str = "LocalProjects";

pub(super) fn owner(state: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return None;
    }
    let created = state.profiles.get(profile)?.created_at;
    Some(format!(
        "{:x}",
        Sha256::digest(format!("{created}/{profile}"))
    ))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    pub(super) site: String,
    pub(super) name: String,
    pub(super) revision: Uuid,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Book {
    version: u8,
    owner: String,
    pub(super) saved: Vec<Saved>,
}

fn valid_owner(owner: &str) -> bool {
    owner.len() == 64 && owner.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Book {
    pub(super) fn empty(owner: String) -> Self {
        Self {
            version: 1,
            owner,
            saved: Vec::new(),
        }
    }

    fn check(&self) -> io::Result<()> {
        let mut sites = HashSet::new();
        let mut revisions = HashSet::new();
        if self.version != 1
            || !valid_owner(&self.owner)
            || self.saved.len() > MAX_SAVED
            || self.saved.iter().any(|entry| {
                !sites.insert(&entry.site)
                    || !revisions.insert(entry.revision)
                    || !label_ok(&entry.name)
                    || Address::from_url(&entry.site).is_none_or(|a| a.site != entry.site)
            })
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub(super) fn read(root: &Path, owner: String) -> io::Result<Self> {
        if !valid_owner(&owner) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let folder = Folder::open(root)?;
        let Some(bytes) = folder.read_path_bounded(&format!("{FOLDER}/{owner}.json"), MAX_BYTES)?
        else {
            return Ok(Self::empty(owner));
        };
        let book: Book = serde_json::from_slice(&bytes)?;
        if book.owner != owner {
            return Err(ErrorKind::PermissionDenied.into());
        }
        book.check()?;
        Ok(book)
    }

    pub(super) fn write(&self, root: &Path) -> io::Result<()> {
        self.check()?;
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_BYTES {
            return Err(ErrorKind::FileTooLarge.into());
        }
        let folder = Folder::open(root)?;
        folder.create_folder(FOLDER)?;
        folder
            .folder_at(FOLDER)?
            .replace(&format!("{}.json", self.owner), &bytes)
    }

    pub(super) fn save(&mut self, address: &Address, name: &str) -> bool {
        let mut name = name.to_owned();
        if let Some(at) = self
            .saved
            .iter()
            .position(|entry| entry.site == address.site)
        {
            let previous = self.saved.remove(at);
            if name.is_empty() {
                name = previous.name;
            }
        } else if self.saved.len() >= MAX_SAVED {
            return false;
        }
        self.saved.insert(
            0,
            Saved {
                site: address.site.clone(),
                name,
                revision: Uuid::new_v4(),
            },
        );
        true
    }
}
