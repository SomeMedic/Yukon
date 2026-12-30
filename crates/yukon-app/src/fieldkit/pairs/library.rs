use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io;
use std::path::Path;
use yukon_fs::beneath::Folder;
use yukon_state::{BrowserState, ProfileId};

use super::Pair;

const VERSION: u8 = 1;
const LIMIT: usize = 64;
const BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Library {
    version: u8,
    pub owner: String,
    pub entries: Vec<Pair>,
}

pub(super) fn owner(state: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return None;
    }
    let at = state.profiles.get(profile)?.created_at;
    Some(format!(
        "{:x}",
        Sha256::digest(format!("{at}/{profile}").as_bytes())
    ))
}

impl Library {
    fn valid(&self, owner: &str) -> bool {
        self.version == VERSION
            && self.owner == owner
            && self.entries.len() <= LIMIT
            && self.entries.iter().enumerate().all(|(i, item)| {
                item.valid() && !self.entries[..i].iter().any(|other| other.same_pages(item))
            })
    }

    pub fn read(root: &Path, owner: &str) -> io::Result<Self> {
        if owner.len() != 64 || !owner.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let root = Folder::open(root)?;
        let Some(bytes) = root.read_path_bounded(&format!("Pairs/{owner}.json"), BYTES)? else {
            return Ok(Self {
                version: VERSION,
                owner: owner.to_owned(),
                entries: Vec::new(),
            });
        };
        serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|book| book.valid(owner))
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    pub fn write(&self, root: &Path) -> io::Result<()> {
        if !self.valid(&self.owner)
            || self.owner.len() != 64
            || !self.owner.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > BYTES {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let root = Folder::open(root)?;
        root.create_folder("Pairs")?;
        root.folder_at("Pairs")?
            .replace(&format!("{}.json", self.owner), &bytes)
    }

    pub fn save(&mut self, item: Pair) -> bool {
        if !item.valid() {
            return false;
        }
        self.entries.retain(|entry| !entry.same_pages(&item));
        if self.entries.len() >= LIMIT {
            return false;
        }
        self.entries.insert(0, item);
        true
    }
}
