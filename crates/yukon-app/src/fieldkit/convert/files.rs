use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path};

use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_fs::beneath::{Folder, file_stamp};
use yukon_fs::fs_modes::EntryStamp;
use yukon_state::downloads::{Download, FileIdentity};

use super::codec::{self, Format};
use super::platform;

const MAX_OUTPUT: usize = 128 * 1024 * 1024;

pub(super) struct DownloadInput<'a> {
    directory: &'a Path,
    pub(super) name: &'a str,
    parent: Folder,
    file: File,
    stamp: EntryStamp,
}

impl<'a> DownloadInput<'a> {
    pub(super) fn from_download(row: &'a Download) -> io::Result<Self> {
        let path = Path::new(&row.path);
        if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let directory = path.parent().ok_or(ErrorKind::InvalidInput)?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(ErrorKind::InvalidInput)?;
        let parent = Folder::open(directory)?;
        let file = parent.open_regular(name)?;
        let stamp = file_stamp(&file)?;
        let size = file.metadata()?.len();
        if size > codec::MAX_BYTES {
            return Err(ErrorKind::FileTooLarge.into());
        }
        if size == 0
            || stamp.executable == Some(true)
            || row
                .file
                .is_some_and(|id| FileIdentity::of_file(&file) != Some(id))
            || (row.received > 0. && row.received != size as f64)
            || parent.entry_stamp(name)? != Some(stamp)
        {
            return Err(ErrorKind::NotFound.into());
        }
        Ok(Self {
            directory,
            name,
            parent,
            file,
            stamp,
        })
    }

    pub(super) fn signature(&self, row: &Download) -> io::Result<String> {
        let fields = serde_json::to_vec(&(
            row.id.as_str(),
            row.path.as_str(),
            row.start_time.map(f64::to_bits),
            row.profile.as_deref(),
            self.parent.id()?,
            self.stamp.stamp,
        ))?;
        Ok(format!("{:x}", Sha256::digest(fields)))
    }

    fn unchanged(&self) -> bool {
        file_stamp(&self.file).ok() == Some(self.stamp)
            && self.parent.entry_stamp(self.name).ok().flatten() == Some(self.stamp)
            && Folder::open(self.directory)
                .and_then(|dir| dir.id())
                .is_ok_and(|id| self.parent.id().is_ok_and(|parent| parent == id))
    }

    pub(super) fn save(
        mut self,
        from: Format,
        to: Format,
        active: impl Fn() -> bool,
    ) -> io::Result<(String, usize)> {
        let mut bytes = Vec::new();
        (&mut self.file)
            .take(codec::MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if !self.unchanged() || !active() {
            return Err(ErrorKind::NotFound.into());
        }
        let mut stage = Stage::new(&self.parent)?;
        codec::convert(&bytes, from, to, |data| {
            if !active() {
                return Err(ErrorKind::NotFound.into());
            }
            stage.add(&data, to)
        })?;
        let stem = Path::new(self.name)
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or(ErrorKind::InvalidInput)?;
        let count = stage.files.len();
        let name = stage.publish(stem, to, || active() && self.unchanged())?;
        Ok((name, count))
    }
}

struct Stage<'a> {
    parent: &'a Folder,
    name: String,
    folder: Folder,
    files: Vec<(String, EntryStamp)>,
    bytes: usize,
}

impl<'a> Stage<'a> {
    fn new(parent: &'a Folder) -> io::Result<Self> {
        let name = format!(".yukon-{}", Uuid::new_v4());
        let folder = platform::create_dir(parent, &name)?;
        Ok(Self {
            parent,
            name,
            folder,
            files: Vec::new(),
            bytes: 0,
        })
    }

    fn add(&mut self, data: &[u8], to: Format) -> io::Result<()> {
        self.bytes = self.bytes.saturating_add(data.len());
        if self.bytes > MAX_OUTPUT {
            return Err(ErrorKind::FileTooLarge.into());
        }
        let name = format!("{:03}.{}", self.files.len() + 1, to.extension());
        let mut file = platform::create_file(&self.folder, &name)?;
        self.files.push((name, file_stamp(&file)?));
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        if let Some((name, stamp)) = self.files.last_mut() {
            let written = self.folder.entry_stamp(name)?.ok_or(ErrorKind::NotFound)?;
            if !stamp.same_object(&written) {
                return Err(ErrorKind::NotFound.into());
            }
            *stamp = written;
        }
        Ok(())
    }

    fn pinned(&self) -> bool {
        self.folder.stamp().is_ok_and(|stamp| {
            self.parent
                .entry_stamp(&self.name)
                .ok()
                .flatten()
                .is_some_and(|entry| stamp.same_object(&entry))
        })
    }

    fn publish(&mut self, stem: &str, to: Format, active: impl Fn() -> bool) -> io::Result<String> {
        let Some((first, _)) = self.files.first() else {
            return Err(ErrorKind::InvalidData.into());
        };
        let single = self.files.len() == 1;
        let (source, from) = if single {
            (&self.folder, first)
        } else {
            (self.parent, &self.name)
        };
        let stem = stem.trim_start_matches('.');
        let stem = if stem.is_empty() { "Yukon" } else { stem };
        let stem = &stem[..stem.floor_char_boundary(180)];
        for index in 1..=1000 {
            let suffix = if index == 1 {
                String::new()
            } else {
                format!(" ({index})")
            };
            let name = if single {
                format!("{stem}{suffix}.{}", to.extension())
            } else {
                format!("{stem} {}{suffix}", to.label())
            };
            if !active()
                || !self.pinned()
                || self.folder.all_names()?.len() != self.files.len()
                || self.files.iter().any(|(file, expected)| {
                    self.folder.entry_stamp(file).ok().flatten() != Some(*expected)
                })
            {
                return Err(ErrorKind::NotFound.into());
            }
            match platform::publish(source, from, self.parent, &name) {
                Ok(()) => {
                    self.files.clear();
                    return Ok(name);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        for (name, saved) in &self.files {
            if self
                .folder
                .entry_stamp(name)
                .ok()
                .flatten()
                .is_some_and(|entry| saved.same_object(&entry))
            {
                self.folder.remove(name);
            }
        }
        if self.pinned() {
            let _ = self.parent.remove_folder(&self.name);
        }
    }
}
