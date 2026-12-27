use super::Problem;
use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "macos")]
mod macos;

type Frames = Box<dyn Iterator<Item = (image::RgbaImage, Duration)>>;

pub(super) const SUPPORTED: bool = cfg!(target_os = "macos");

pub(super) fn frames(path: &Path) -> Result<Frames, Problem> {
    let meta = path.symlink_metadata().map_err(|_| Problem::Read)?;
    if !meta.is_file() {
        return Err(Problem::Read);
    }
    if meta.len() > super::storage::LIMIT {
        return Err(Problem::Size);
    }
    #[cfg(target_os = "macos")]
    {
        let mut reader = macos::Movie::open(path).ok_or(Problem::Decode)?;
        Ok(Box::new(std::iter::from_fn(move || reader.next_frame())))
    }
    #[cfg(not(target_os = "macos"))]
    Err(Problem::Format)
}
