use super::*;
use image::{Rgba, RgbaImage};

fn sample() -> DynamicImage {
    let mut image = RgbaImage::from_pixel(32, 18, Rgba([255, 0, 0, 255]));
    for y in 9..18 {
        for x in 0..32 {
            image.put_pixel(x, y, Rgba([0, 0, 255, 255]));
        }
    }
    image.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
    DynamicImage::ImageRgba8(image)
}

fn pages(bytes: &[u8], from: Format, to: Format) -> io::Result<Vec<Vec<u8>>> {
    let mut output = Vec::new();
    convert(bytes, from, to, |data| {
        output.push(data);
        Ok(())
    })?;
    Ok(output)
}

#[test]
fn every_pair_round_trips_real_pixels_without_mirroring() {
    for from in Format::ALL {
        let bytes = encode(sample(), from).unwrap();
        for to in Format::ALL {
            if from == to || (from == Format::Pdf && !PDF_INPUT) {
                continue;
            }
            let converted = pages(&bytes, from, to).unwrap();
            assert_eq!(converted.len(), 1);
            let one = &converted[0];
            let data = if to == Format::Pdf {
                assert!(one.starts_with(b"%PDF-"));
                if !PDF_INPUT {
                    continue;
                }
                pages(one, to, Format::Png).unwrap().remove(0)
            } else {
                assert_eq!(image::guess_format(one).unwrap(), to.raster().unwrap());
                one.clone()
            };
            let decoded = image::load_from_memory(&data).unwrap().to_rgba8();
            assert_eq!(decoded.dimensions(), (32, 18));
            assert!(decoded.get_pixel(10, 4)[0] > 220, "{from:?} to {to:?}");
            assert!(decoded.get_pixel(10, 14)[2] > 220, "{from:?} to {to:?}");
            if matches!(from, Format::Png | Format::Webp)
                && matches!(to, Format::Png | Format::Webp)
            {
                assert_eq!(decoded.get_pixel(0, 0)[3], 0);
            }
        }
    }
}

#[test]
fn malformed_mislabeled_empty_and_oversized_inputs_do_not_emit_anything() {
    let png = encode(sample(), Format::Png).unwrap();
    let mut emitted = 0;
    for (bytes, from) in [
        (&png[..], Format::Jpeg),
        (&png[..20], Format::Png),
        (&b"RIFF\x04\x00\x00\x00WEBP"[..], Format::Webp),
        (&b"%PDF-1.6\n%%EOF"[..], Format::Pdf),
        (&[][..], Format::Png),
    ] {
        let to = if from == Format::Webp {
            Format::Png
        } else {
            Format::Webp
        };
        assert!(
            convert(bytes, from, to, |_| {
                emitted += 1;
                Ok(())
            })
            .is_err()
        );
    }
    assert_eq!(emitted, 0);
    for (w, h) in [(0, 1), (8193, 5), (6000, 6000), (u32::MAX, u32::MAX)] {
        assert!(dimensions(w, h).is_err());
    }
}

#[test]
fn malformed_metadata_lengths_and_animated_webp_are_refused() {
    let mut bytes = encode(sample(), Format::Webp).unwrap();
    assert!(check_webp(&bytes).is_ok());
    bytes.extend_from_slice(b"EXIF\xff\xff\xff\xff");
    let length = (bytes.len() as u32 - 8).to_le_bytes();
    bytes[4..8].copy_from_slice(&length);
    assert_eq!(
        decode(&bytes, Format::Webp).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
    let position = bytes.len() - 8;
    bytes[position..].copy_from_slice(b"ANIM\0\0\0\0");
    assert_eq!(
        decode(&bytes, Format::Webp).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
}

#[test]
fn transparent_pixels_are_white_in_opaque_formats() {
    let input = DynamicImage::ImageRgba8(RgbaImage::new(16, 16));
    let bytes = encode(input, Format::Jpeg).unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap().into_rgb8();
    assert!(decoded.as_raw().iter().all(|&channel| channel > 250));
}
