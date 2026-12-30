use std::io;
use std::path::Path;

use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_state::ProfileId;

use super::{Snapshot, digest, safe_url};

pub(super) const MAX_RECORDS: usize = 96;
const MAX_BYTES: usize = 512 * 1024;
pub(super) const MAX_TEXT: usize = 320 * 1024;
pub(super) const SCHEMA: u8 = 1;

fn owner(profile: &ProfileId, created: i64) -> io::Result<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(digest(&format!("{created}/{profile}")))
}

pub(super) fn existing(root: &Path, profile: &ProfileId, created: i64) -> io::Result<Folder> {
    let key = owner(profile, created)?;
    Folder::open(root)?.folder_at("Snapshots")?.folder_at(&key)
}

pub(super) fn open(root: &Path, profile: &ProfileId, created: i64) -> io::Result<Folder> {
    let key = owner(profile, created)?;
    let root = Folder::open(root)?;
    root.create_folder("Snapshots")?;
    let copies = root.folder_at("Snapshots")?;
    copies.create_folder(&key)?;
    copies.folder_at(&key)
}

pub(super) fn list(folder: &Folder) -> io::Result<Vec<Uuid>> {
    let mut items = Vec::new();
    for name in folder.names()? {
        if let Some(key) = name.strip_suffix(".json")
            && let Ok(id) = Uuid::parse_str(key)
            && id.to_string() == key
            && let Some(at) = folder.regular_modified(&name)?
        {
            items.push((at, id));
        }
    }
    items.sort_unstable_by(|a, b| b.cmp(a));
    Ok(items.into_iter().map(|(_, id)| id).collect())
}

fn valid(copy: &Snapshot) -> bool {
    copy.version == SCHEMA
        && copy.title.len() <= 640
        && copy.page.len() == 64
        && copy.page.bytes().all(|b| b.is_ascii_hexdigit())
        && !copy.text.trim().is_empty()
        && copy.text.len() <= MAX_TEXT
        && !copy.url.contains(['?', '#'])
        && safe_url(&copy.url)
}

pub(super) fn read(folder: &Folder, id: Uuid) -> io::Result<Snapshot> {
    let bytes = folder
        .read_path_bounded(&format!("{id}.json"), MAX_BYTES)?
        .ok_or(io::ErrorKind::NotFound)?;
    serde_json::from_slice(&bytes)
        .ok()
        .filter(valid)
        .ok_or(io::ErrorKind::InvalidData.into())
}

pub(super) fn save(folder: &Folder, copy: &Snapshot) -> io::Result<Uuid> {
    if !valid(copy) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let bytes = serde_json::to_vec(copy)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    if list(folder)?.len() >= MAX_RECORDS {
        return Err(io::ErrorKind::StorageFull.into());
    }
    let id = Uuid::new_v4();
    folder.replace(&format!("{id}.json"), &bytes)?;
    Ok(id)
}

pub(super) fn delete(folder: &Folder, id: Uuid) -> io::Result<()> {
    let name = format!("{id}.json");
    if folder.regular_size(&name)?.is_none() {
        return Err(io::ErrorKind::NotFound.into());
    }
    folder.remove(&name);
    if folder.regular_size(&name)?.is_some() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
