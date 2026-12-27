use super::*;
use crate::tests::support::{Browser, settle};
use gpui::{TestAppContext, px, size};
use std::fs;
use std::time::Duration;

pub(super) fn tiny_gif() -> Vec<u8> {
    let mut data = Vec::new();
    let mut gif = image::codecs::gif::GifEncoder::new(&mut data);
    for value in [30, 120, 242] {
        gif.encode_frame(image::Frame::from_parts(
            image::RgbaImage::from_pixel(8, 4, image::Rgba([value, 23, 9, 255])),
            0,
            0,
            image::Delay::from_numer_denom_ms(80, 1),
        ))
        .unwrap();
    }
    drop(gif);
    data
}

#[test]
fn all_stock_scenes_are_real_infinite_loops_with_distinct_art() {
    let mut names = std::collections::HashSet::new();
    for theme in BrowserTheme::ALL {
        for dark in [false, true] {
            let scene = Scene::new(theme, dark);
            assert!(names.insert(scene.name()));
            let bytes = scene.animation();
            assert!(bytes.len() <= storage::LIMIT as usize);
            assert!(bytes.windows(14).any(|s| s == b"NETSCAPE2.0\x03\x01\x00"));
            let mut decoder = playback::gif(bytes).expect("stock GIF");
            let (first, delay) = decoder.next_frame().unwrap();
            assert!(first.width() >= 1100 && first.height() >= 690);
            assert!((Duration::from_millis(40)..=Duration::from_millis(100)).contains(&delay));
            let (second, _) = decoder.next_frame().unwrap();
            assert!(first != second);
        }
    }
}

#[test]
fn file_boundaries_formats_and_bad_images() {
    use storage::{Kind, LIMIT, inspect};
    let gif = tiny_gif();
    assert_eq!(inspect(&gif, LIMIT), Ok(Kind::Gif));
    assert_eq!(inspect(&gif, LIMIT + 1), Err(Problem::Size));
    for invalid in [
        b"".as_slice(),
        b"gif",
        b"<html>",
        b"GIF89a",
        b"\x00\x00\x00\x08ftyp",
        b"\x89PNG\r\n\x1a\n",
    ] {
        assert!(inspect(invalid, invalid.len() as u64).is_err());
    }
    let mut huge = gif.clone();
    huge[6..10].fill(255);
    assert!(playback::gif(&huge).is_none());
    let mut frames = playback::gif(&gif).unwrap();
    for value in [30, 120, 242] {
        let (frame, delay) = frames.next_frame().unwrap();
        assert_eq!(delay, Duration::from_millis(80));
        assert_eq!(frame.get_pixel(0, 0).0, [9, 23, value, 255]);
    }
    assert!(frames.next_frame().is_none());
}

#[cfg(unix)]
#[test]
fn a_failed_replacement_preserves_the_local_copy_in_every_slot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Wallpapers");
    let upload = dir.path().join("картинка.gif");
    let gif = tiny_gif();
    for theme in BrowserTheme::ALL {
        for dark in [false, true] {
            let scene = Scene::new(theme, dark);
            fs::write(&upload, &gif).unwrap();
            let saved = storage::save(&root, scene, &upload).unwrap();
            assert_eq!(saved, storage::Kind::Gif);
            fs::remove_file(&upload).unwrap();
            assert_eq!(storage::existing(&root, scene), Some(saved));
            fs::write(&upload, b"GIF89a\x08\x00\x04\x00garbage;").unwrap();
            assert!(storage::save(&root, scene, &upload).is_err());
            fs::File::create(&upload)
                .unwrap()
                .set_len(storage::LIMIT + 1)
                .unwrap();
            assert_eq!(storage::save(&root, scene, &upload), Err(Problem::Size));
            assert_eq!(fs::read(scene.path(&root)).unwrap(), gif);
        }
    }
    assert_eq!(fs::read_dir(&root).unwrap().count(), 6);
    for idx in 0..6 {
        storage::reset(&root, Scene(idx)).unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 5 - idx);
    }
}

#[cfg(unix)]
#[gpui::test]
fn appearance_upload_cancel_replace_error_and_reset(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("мой фон.gif");
    fs::write(&source, tiny_gif()).unwrap();
    let browser = Browser::open_themed(cx);
    cx.update(|cx| install(cx, dir.path()));
    cx.simulate_window_resize(browser.handle.into(), size(px(1360.), px(852.)));
    let id = browser.new_tab(cx, "yukon://appearance");
    browser.activate_tab(cx, &id);
    settle(&browser, cx);
    for choice in [None, Some(source.clone()), Some(source.clone())] {
        browser.click(cx, "wallpaper-choose");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.files && !options.multiple && !options.directories);
            choice.clone().map(|path| vec![path])
        });
        settle(&browser, cx);
        if choice.is_some() {
            browser.drawn(cx, "wallpaper-reset");
            fs::write(&source, b"invalid").unwrap();
        }
    }
    browser.drawn(cx, "wallpaper-error");
    browser.click(cx, "wallpaper-reset");
    settle(&browser, cx);
    assert_eq!(
        fs::read_dir(dir.path().join("Wallpapers")).unwrap().count(),
        0
    );
}
