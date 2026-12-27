use super::{Problem, Scene, movie, playback};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) const LIMIT: u64 = 20 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Gif,
    Mp4,
}

pub(super) fn inspect(bytes: &[u8], size: u64) -> Result<Kind, Problem> {
    if size > LIMIT {
        return Err(Problem::Size);
    }
    if bytes.len() >= 13 && matches!(&bytes[..6], b"GIF87a" | b"GIF89a") {
        return Ok(Kind::Gif);
    }
    if movie::SUPPORTED
        && bytes.len() >= 16
        && &bytes[4..8] == b"ftyp"
        && !matches!(&bytes[8..12], b"qt  " | b"avif" | b"heic" | b"mif1")
    {
        return Ok(Kind::Mp4);
    }
    Err(Problem::Format)
}

fn checked_file(path: &Path) -> Result<File, Problem> {
    let meta = path.symlink_metadata().map_err(|_| Problem::Read)?;
    if !meta.is_file() {
        return Err(Problem::Read);
    }
    if meta.len() > LIMIT {
        return Err(Problem::Size);
    }
    File::open(path).map_err(|_| Problem::Read)
}

fn check_directory(root: &Path) -> Result<(), Problem> {
    if root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        Ok(())
    } else {
        Err(Problem::Save)
    }
}

pub(super) fn existing(root: &Path, scene: Scene) -> Option<Kind> {
    check_directory(root).ok()?;
    let mut file = checked_file(&scene.path(root)).ok()?;
    let mut header = [0; 16];
    file.read_exact(&mut header).ok()?;
    inspect(&header, file.metadata().ok()?.len()).ok()
}

pub(super) fn read(path: &Path) -> Result<(Kind, Vec<u8>), Problem> {
    let file = checked_file(path)?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Problem::Read)?;
    let kind = inspect(&bytes, bytes.len() as u64)?;
    Ok((kind, bytes))
}

pub(super) fn save(root: &Path, scene: Scene, source: &Path) -> Result<Kind, Problem> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (kind, bytes) = read(source)?;
    if kind == Kind::Gif {
        let mut decoder = playback::gif(&bytes).ok_or(Problem::Decode)?;
        decoder.next_frame().ok_or(Problem::Decode)?;
    }
    fs::create_dir_all(root).map_err(|_| Problem::Save)?;
    check_directory(root)?;
    let temp = root.join(format!(
        ".import-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp).map_err(|_| Problem::Save)?;
    let result = (|| {
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| Problem::Save)?;
        drop(file);
        if kind == Kind::Mp4 {
            let mut video = movie::frames(&temp)?;
            video.next().ok_or(Problem::Decode)?;
            video.next().ok_or(Problem::Decode)?;
        }
        fs::rename(&temp, scene.path(root)).map_err(|_| Problem::Save)?;
        Ok(kind)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub(super) fn reset(root: &Path, scene: Scene) -> Result<(), Problem> {
    check_directory(root)?;
    match fs::remove_file(scene.path(root)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Problem::Save),
    }
}
