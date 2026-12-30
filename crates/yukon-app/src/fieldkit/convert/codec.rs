use std::io::{self, Cursor, ErrorKind, Write};

use flate2::{Compression, write::ZlibEncoder};
use image::codecs::{
    jpeg::{JpegDecoder, JpegEncoder},
    png::{PngDecoder, PngEncoder},
    webp::{WebPDecoder, WebPEncoder},
};
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, Limits, Rgb, RgbImage};

use crate::platform::convert_pdf as pdf;

#[cfg(test)]
#[path = "codec_tests.rs"]
mod tests;

pub(super) const PDF_INPUT: bool = pdf::MAX_PAGES > 0;
pub(super) const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 16_777_216;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Format {
    Png,
    Jpeg,
    Webp,
    Pdf,
}

impl Format {
    pub(super) const ALL: [Self; 4] = [Self::Png, Self::Jpeg, Self::Webp, Self::Pdf];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Pdf => "PDF",
        }
    }

    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Pdf => "pdf",
        }
    }

    fn raster(self) -> Option<ImageFormat> {
        match self {
            Self::Png => Some(ImageFormat::Png),
            Self::Jpeg => Some(ImageFormat::Jpeg),
            Self::Webp => Some(ImageFormat::WebP),
            Self::Pdf => None,
        }
    }
}

fn dimensions(width: u32, height: u32) -> io::Result<u64> {
    let count = u64::from(width) * u64::from(height);
    if count == 0 || count > MAX_PIXELS || width.max(height) > MAX_SIDE {
        return Err(ErrorKind::FileTooLarge.into());
    }
    Ok(count)
}

fn image_error(error: ImageError) -> io::Error {
    match error {
        ImageError::Limits(_) => ErrorKind::FileTooLarge.into(),
        _ => ErrorKind::InvalidData.into(),
    }
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(8 * MAX_PIXELS);
    limits
}

fn read(mut decoder: impl ImageDecoder) -> io::Result<DynamicImage> {
    let (width, height) = decoder.dimensions();
    dimensions(width, height)?;
    decoder.set_limits(limits()).map_err(image_error)?;
    let rotation = decoder.orientation().map_err(image_error)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(image_error)?;
    image.apply_orientation(rotation);
    Ok(image)
}

fn check_webp(bytes: &[u8]) -> io::Result<()> {
    let length = |h: &[u8; 8]| u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
    let (header, data) = bytes
        .split_first_chunk::<8>()
        .ok_or(ErrorKind::InvalidData)?;
    if length(header) != data.len() {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut chunks = data.strip_prefix(b"WEBP").ok_or(ErrorKind::InvalidData)?;
    while !chunks.is_empty() {
        let (header, rest) = chunks
            .split_first_chunk::<8>()
            .ok_or(ErrorKind::InvalidData)?;
        if matches!(&header[..4], b"ANIM" | b"ANMF") {
            return Err(ErrorKind::Unsupported.into());
        }
        let size = length(header);
        if size > rest.len() {
            return Err(ErrorKind::InvalidData.into());
        }
        chunks = rest
            .get(size.next_multiple_of(2)..)
            .ok_or(ErrorKind::InvalidData)?;
    }
    Ok(())
}

fn decode(bytes: &[u8], from: Format) -> io::Result<DynamicImage> {
    if Some(image::guess_format(bytes).map_err(image_error)?) != from.raster() {
        return Err(ErrorKind::InvalidData.into());
    }
    let input = Cursor::new(bytes);
    match from {
        Format::Png => {
            let decoder = PngDecoder::with_limits(input, limits()).map_err(image_error)?;
            if decoder.is_apng().map_err(image_error)? {
                return Err(ErrorKind::Unsupported.into());
            }
            read(decoder)
        }
        Format::Jpeg => read(JpegDecoder::new(input).map_err(image_error)?),
        Format::Webp => {
            check_webp(bytes)?;
            let decoder = WebPDecoder::new(input).map_err(image_error)?;
            if decoder.has_animation() {
                return Err(ErrorKind::Unsupported.into());
            }
            read(decoder)
        }
        Format::Pdf => Err(ErrorKind::InvalidData.into()),
    }
}

fn opaque(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let rgba = image.into_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        Rgb([r, g, b].map(|c| {
            let opacity = u16::from(a);
            (255 - opacity + (u16::from(c) * opacity + 127) / 255) as u8
        }))
    })
}

fn document(image: RgbImage) -> io::Result<Vec<u8>> {
    let width = f64::from(image.width()) / 2.;
    let height = f64::from(image.height()) / 2.;
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![out.len()];
    writeln!(out, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj")?;
    offsets.push(out.len());
    writeln!(
        out,
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj"
    )?;
    offsets.push(out.len());
    writeln!(
        out,
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /XObject << /Im 5 0 R >> >> /Contents 4 0 R >>\nendobj"
    )?;
    let commands = format!("q {width} 0 0 {height} 0 0 cm /Im Do Q\n");
    offsets.push(out.len());
    writeln!(
        out,
        "4 0 obj\n<< /Length {} >>\nstream\n{commands}endstream\nendobj",
        commands.len()
    )?;
    offsets.push(out.len());
    writeln!(
        out,
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length 6 0 R >>\nstream",
        image.width(),
        image.height()
    )?;
    let start = out.len();
    let mut stream = ZlibEncoder::new(&mut out, Compression::fast());
    stream.write_all(image.as_raw())?;
    stream.finish()?;
    let length = out.len() - start;
    writeln!(out, "\nendstream\nendobj")?;
    offsets.push(out.len());
    writeln!(out, "6 0 obj\n{length}\nendobj")?;
    let start = out.len();
    writeln!(out, "xref\n0 7\n0000000000 65535 f ")?;
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ")?;
    }
    writeln!(
        out,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
    )?;
    Ok(out)
}

fn encode(image: DynamicImage, to: Format) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    match to {
        Format::Pdf => return document(opaque(image)),
        Format::Jpeg => JpegEncoder::new_with_quality(&mut out, 92).encode_image(&opaque(image)),
        Format::Png => image.write_with_encoder(PngEncoder::new(&mut out)),
        Format::Webp => image.write_with_encoder(WebPEncoder::new_lossless(&mut out)),
    }
    .map_err(image_error)?;
    Ok(out)
}

pub(super) fn convert(
    bytes: &[u8],
    from: Format,
    to: Format,
    mut emit: impl FnMut(Vec<u8>) -> io::Result<()>,
) -> io::Result<()> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ErrorKind::FileTooLarge.into());
    }
    if from == to || bytes.is_empty() {
        return Err(ErrorKind::InvalidData.into());
    }
    if from == Format::Pdf {
        return pdf::render(bytes, dimensions, |image| emit(encode(image, to)?));
    }
    emit(encode(decode(bytes, from)?, to)?)
}
