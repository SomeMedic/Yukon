use std::io;
use std::path::Path;

use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_state::ProfileId;

use super::Workbench;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_RECORDS: usize = 32;

pub(super) fn key(profile: &ProfileId, created: i64) -> io::Result<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(format!(
        "{:x}",
        Sha256::digest(format!("{created}/{profile}").as_bytes())
    ))
}

pub(super) fn open(root: &Path, owner: &str) -> io::Result<Folder> {
    if owner.len() != 64 || !owner.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let root = Folder::open(root)?;
    root.create_folder("Workbenches")?;
    let parent = root.folder_at("Workbenches")?;
    parent.create_folder(owner)?;
    parent.folder_at(owner)
}

pub(super) fn list(folder: &Folder) -> io::Result<Vec<Uuid>> {
    let mut entries = Vec::new();
    for name in folder.names()? {
        if let Some(key) = name.strip_suffix(".json")
            && let Ok(id) = Uuid::parse_str(key)
            && id.to_string() == key
            && let Some(time) = folder.regular_modified(&name)?
        {
            entries.push((time, id));
        }
    }
    entries.sort_unstable_by(|a, b| b.cmp(a));
    Ok(entries.into_iter().map(|(_, id)| id).collect())
}

fn decode(bytes: &[u8], owner: &str) -> io::Result<Workbench> {
    serde_json::from_slice::<Workbench>(bytes)
        .ok()
        .filter(|bench| bench.valid(owner))
        .ok_or(io::ErrorKind::InvalidData.into())
}

pub(super) fn read(folder: &Folder, owner: &str, id: Uuid) -> io::Result<Workbench> {
    let bytes = folder
        .read_path_bounded(&format!("{id}.json"), MAX_BYTES)?
        .ok_or(io::ErrorKind::NotFound)?;
    decode(&bytes, owner)
}

pub(super) fn save(folder: &Folder, owner: &str, bench: &Workbench) -> io::Result<Uuid> {
    if list(folder)?.len() >= MAX_RECORDS {
        return Err(io::ErrorKind::StorageFull.into());
    }
    let bytes = serde_json::to_vec(bench)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    decode(&bytes, owner)?;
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
