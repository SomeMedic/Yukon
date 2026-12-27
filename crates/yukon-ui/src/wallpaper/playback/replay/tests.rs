use super::*;

fn frame(dots: &[u8]) -> RgbaImage {
    RgbaImage::from_fn(dots.len() as u32, 1, |x, _| {
        let c = dots[x as usize];
        image::Rgba([c, 255 - c, c / 3, c])
    })
}

#[test]
fn every_pair_of_small_pixel_masks_replays_across_the_loop_boundary() {
    for left in 0..64 {
        for right in 0..64 {
            let make =
                |mask: u32| frame(&std::array::from_fn::<_, 6, _>(|i| ((mask >> i) & 1) as u8));
            let pair = [
                (make(left), Duration::from_millis(60)),
                (make(right), Duration::from_millis(80)),
            ];
            let mut recorder = Recorder::new();
            for (pixels, time) in &pair {
                recorder.capture(pixels, *time).unwrap();
            }
            let mut seen = 0;
            recorder.finish().unwrap().play(|pixels, time| {
                assert_eq!((pixels, time), pair[seen % 2]);
                seen += 1;
                seen < 5
            });
            assert_eq!(seen, 5);
        }
    }
}

#[test]
fn runs_span_long_gaps_and_changes_without_wrapping_the_palette() {
    for skip in [0, 15, 16, 254, 255, 256, 510, 8192] {
        for len in [1, 16, 254, 255, 256, 512, 1025] {
            let mut pixels = frame(&vec![0; skip + len]);
            let mut changed = pixels.clone();
            for (i, pixel) in changed.pixels_mut().skip(skip).enumerate() {
                pixel.0 = [i as u8, 255, 1, 17];
            }
            let mut palette = Recorder::new().palette;
            let change =
                Change::capture(&pixels, &changed, Duration::ZERO, &mut palette, MAX_BYTES)
                    .unwrap();
            change.apply(&mut pixels, &palette.colors);
            assert_eq!(pixels, changed);
        }
    }
}

#[test]
fn oversized_or_non_palette_loops_fall_back_to_streaming() {
    let small = frame(&[0, 0]);
    let mut recorder = Recorder::new();
    recorder.capture(&small, Duration::ZERO).unwrap();
    assert!(recorder.capture(&frame(&[0]), Duration::ZERO).is_none());
    recorder.remaining = 0;
    assert!(recorder.capture(&frame(&[1, 0]), Duration::ZERO).is_none());
    assert!(recorder.finish().is_none());
    let mut recorder = Recorder::new();
    for _ in 0..MAX_FRAMES {
        recorder.capture(&small, Duration::ZERO).unwrap();
    }
    assert!(recorder.capture(&small, Duration::ZERO).is_none());
    let many = RgbaImage::from_fn(257, 1, |x, _| {
        image::Rgba([x as u8, (x >> 8) as u8, 1, 255])
    });
    let mut recorder = Recorder::new();
    recorder.capture(&frame(&[0; 257]), Duration::ZERO).unwrap();
    assert!(recorder.capture(&many, Duration::ZERO).is_none());
}

#[test]
#[cfg(not(debug_assertions))]
fn stock_replay_is_lossless() {
    for index in 0..6 {
        let scene = super::super::Scene(index);
        let data = scene.animation();
        let mut reader = super::super::gif(data).unwrap();
        let mut recorder = Recorder::new();
        let mut count = 0;
        while let Some((pixels, delay)) = reader.next_frame() {
            assert!(
                recorder.capture(&pixels, delay).is_some(),
                "{} #{count}",
                scene.name()
            );
            count += 1;
        }
        assert_eq!(count, [64, 64, 96, 96, 108, 108][index]);
        let replay = recorder.finish().unwrap();
        let bytes: usize = replay.changes.iter().map(|c| c.runs.len()).sum();
        let mut expected = super::super::gif(data).unwrap();
        let mut checked = 0;
        replay.play(|pixels, delay| {
            let (raw, duration) = expected.next_frame().unwrap();
            assert_eq!(pixels.dimensions(), raw.dimensions());
            assert!(
                pixels.as_raw() == raw.as_raw(),
                "{} #{checked}",
                scene.name()
            );
            assert_eq!(delay, duration);
            checked += 1;
            checked < count
        });
        assert_eq!(checked, count);
        assert!(expected.next_frame().is_none());
        eprintln!("{}: {count} exact frames, {bytes} bytes", scene.name());
    }
}
