use super::*;
#[cfg(unix)]
use crate::wallpaper::{self, storage};
#[cfg(unix)]
use std::fs;

#[test]
fn only_two_active_recordings_per_app_and_departures_free_capacity() {
    let mut budget = ReplayBudget::default();
    let first = budget.acquire().unwrap();
    let second = budget.acquire().unwrap();
    assert!(budget.acquire().is_none());
    assert!(ReplayBudget::default().acquire().is_some());
    drop(first);
    let replacement = budget.acquire().unwrap();
    assert!(budget.acquire().is_none());
    drop((second, replacement));
    assert!(budget.acquire().is_some());
}

#[cfg(unix)]
fn sample(kind: Kind, data: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("файл без расширения");
    fs::write(&file, data).unwrap();
    let root = dir.path().join("Wallpapers");
    let scene = Scene::new(BrowserTheme::Canoe, true);
    let installed = storage::save(&root, scene, &file).unwrap();
    assert_eq!(kind, installed);
    fs::remove_file(file).unwrap();
    assert_eq!(storage::existing(&root, scene), Some(kind));
    let mut source = Source {
        scene,
        custom: Some((scene.path(&root), kind)),
        revision: 1,
        still: false,
        round: false,
    };
    let mut samples = Vec::new();
    decode(
        &source,
        ReplayBudget::default().acquire(),
        |(frame, delay)| {
            assert!(!delay.is_zero());
            assert_eq!(frame.frame_count(), 1);
            samples.push(frame.as_bytes(0).unwrap()[..4].to_vec());
            samples.len() < 30
        },
    );
    assert_eq!(samples.len(), 30);
    if kind == Kind::Gif {
        for (index, pixel) in samples.iter().enumerate() {
            assert_eq!(pixel[2], [30, 120, 242][index % 3]);
        }
    }
    source.still = true;
    let mut still = Vec::new();
    decode(&source, None, |(frame, _)| {
        still.push(frame.as_bytes(0).unwrap()[..4].to_vec());
        still.len() < 3
    });
    assert_eq!(still, samples[..1]);
}

#[cfg(unix)]
#[test]
fn loops_local_gif_until_detached_and_holds_one_frame_when_motion_is_reduced() {
    sample(Kind::Gif, &wallpaper::tests::tiny_gif());
}

#[cfg(target_os = "macos")]
#[test]
fn reopens_local_mp4_at_eof_and_holds_one_frame_when_motion_is_reduced() {
    sample(Kind::Mp4, include_bytes!("../movie/rotated.mp4"));
}
