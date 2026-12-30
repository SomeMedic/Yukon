use std::fs::File;
use std::io;

use yukon_fs::beneath::Folder;

#[cfg(unix)]
pub(super) fn create_dir(parent: &Folder, name: &str) -> io::Result<Folder> {
    yukon_fs::atomic::mkdir_at(parent, name, 0o700)?;
    parent.folder_at(name)
}

#[cfg(windows)]
pub(super) fn create_dir(parent: &Folder, name: &str) -> io::Result<Folder> {
    parent.create_folder_new(name)
}

#[cfg(unix)]
pub(super) fn create_file(parent: &Folder, name: &str) -> io::Result<File> {
    yukon_fs::atomic::create_file_excl_at(parent, name, 0o600).map(File::from)
}

#[cfg(windows)]
pub(super) fn create_file(parent: &Folder, name: &str) -> io::Result<File> {
    parent.create_regular(name)
}

#[cfg(unix)]
pub(super) fn publish(
    source: &Folder,
    from: &str,
    destination: &Folder,
    to: &str,
) -> io::Result<()> {
    yukon_fs::atomic::rename_excl_at(source, from, destination, to)
}

#[cfg(windows)]
pub(super) fn publish(
    source: &Folder,
    from: &str,
    destination: &Folder,
    to: &str,
) -> io::Result<()> {
    source.move_entry(from, destination, to, false)
}
