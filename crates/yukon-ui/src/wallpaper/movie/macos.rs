use std::ffi::{CString, c_char, c_void};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::NonNull;
use std::time::Duration;

use image::RgbaImage;

unsafe extern "C" {
    fn yukon_movie_open(path: *const c_char, width: *mut u32, height: *mut u32) -> *mut c_void;
    fn yukon_movie_next(reader: *mut c_void, pixels: *mut u8, size: usize) -> f64;
    fn yukon_movie_close(reader: *mut c_void);
}

pub struct Movie {
    reader: NonNull<c_void>,
    width: u32,
    height: u32,
}

impl Movie {
    pub fn open(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        complete_container(BufReader::new(file), meta.len())?;
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let (mut width, mut height) = (0, 0);
        let reader =
            NonNull::new(unsafe { yukon_movie_open(path.as_ptr(), &mut width, &mut height) })?;
        Some(Self {
            reader,
            width,
            height,
        })
    }

    pub fn next_frame(&mut self) -> Option<(RgbaImage, Duration)> {
        let mut frame = RgbaImage::new(self.width, self.height);
        let seconds =
            unsafe { yukon_movie_next(self.reader.as_ptr(), frame.as_mut_ptr(), frame.len()) };
        (seconds > 0.).then(|| (frame, Duration::from_secs_f64(seconds)))
    }
}

impl Drop for Movie {
    fn drop(&mut self) {
        unsafe { yukon_movie_close(self.reader.as_ptr()) };
    }
}

fn complete_container(mut source: impl Read + Seek, mut remaining: u64) -> Option<()> {
    let mut first = true;
    let (mut moov, mut mdat) = (false, false);
    while remaining > 0 {
        let mut header = [0; 8];
        source.read_exact(&mut header).ok()?;
        let tag = &header[4..];
        let (size, prefix) = match u32::from_be_bytes(header[..4].try_into().ok()?) {
            0 => (remaining, 8),
            1 => {
                let mut large = [0; 8];
                source.read_exact(&mut large).ok()?;
                (u64::from_be_bytes(large), 16)
            }
            n => (u64::from(n), 8),
        };
        let payload = size.checked_sub(prefix)?;
        remaining = remaining.checked_sub(size)?;
        if first && (tag != b"ftyp" || payload < 8) {
            return None;
        }
        first = false;
        moov |= tag == b"moov" && payload > 0;
        mdat |= tag == b"mdat" && payload > 0;
        source.seek_relative(i64::try_from(payload).ok()?).ok()?;
    }
    (moov && mdat).then_some(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn movie_requires_complete_local_metadata_and_media() {
        let video = include_bytes!("rotated.mp4");
        let accepts =
            |bytes: &[u8]| complete_container(Cursor::new(bytes), bytes.len() as u64).is_some();
        assert!(accepts(video));
        for len in 0..video.len() {
            assert!(!accepts(&video[..len]), "truncated at {len}");
        }
        for tag in [b"ftyp", b"moov", b"mdat"] {
            let mut bytes = *video;
            let i = bytes.windows(4).position(|v| v == tag).unwrap();
            bytes[i..i + 4].copy_from_slice(b"free");
            assert!(!accepts(&bytes));
        }
        let mut bytes = *video;
        bytes[0..4].copy_from_slice(&1u32.to_be_bytes());
        for size in [0, 8, 15, 16, u64::MAX] {
            bytes[8..16].copy_from_slice(&size.to_be_bytes());
            assert!(!accepts(&bytes));
        }
    }

    #[test]
    fn movie_respects_rotation_bgra_frame_budget_and_playback_time() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wallpaper/movie/rotated.mp4");
        let mut movie = Movie::open(&path).unwrap();
        let mut duration = Duration::ZERO;
        for _ in 0..12 {
            let (frame, delay) = movie.next_frame().unwrap();
            assert_eq!(frame.dimensions(), (64, 96));
            let top = frame.get_pixel(32, 16).0;
            let bottom = frame.get_pixel(32, 80).0;
            assert!(top[0] < 10 && top[2] > 245 && top[3] == 255);
            assert!(bottom[0] > 245 && bottom[2] < 10 && bottom[3] == 255);
            duration += delay;
        }
        assert!(duration.abs_diff(Duration::from_millis(500)) < Duration::from_millis(1));
        assert!(movie.next_frame().is_none());
    }
}
