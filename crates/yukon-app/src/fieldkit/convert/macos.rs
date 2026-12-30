use std::ffi::c_void;
use std::io::{self, ErrorKind};
use std::ptr::NonNull;

use image::{DynamicImage, RgbaImage};
use objc2_core_foundation::{CFData, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColorSpace, CGDataProvider, CGImageAlphaInfo, kCGColorSpaceSRGB};

const CROP_BOX: i32 = 1;
pub(crate) const MAX_PAGES: usize = 64;
const PIXEL_BUDGET: u64 = 96_000_000;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPDFDocumentCreateWithProvider(provider: &CGDataProvider) -> *mut c_void;
    fn CGPDFDocumentIsEncrypted(document: *mut c_void) -> bool;
    fn CGPDFDocumentGetNumberOfPages(document: *mut c_void) -> usize;
    fn CGPDFDocumentGetPage(document: *mut c_void, number: usize) -> *mut c_void;
    fn CGPDFDocumentRelease(document: *mut c_void);
    fn CGPDFPageGetBoxRect(page: *mut c_void, kind: i32) -> CGRect;
    fn CGPDFPageGetRotationAngle(page: *mut c_void) -> i32;
    fn CGPDFPageGetDrawingTransform(
        page: *mut c_void,
        kind: i32,
        rect: CGRect,
        rotate: i32,
        preserve_aspect: bool,
    ) -> CGAffineTransform;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        info: u32,
    ) -> *mut c_void;
    fn CGContextConcatCTM(context: *mut c_void, matrix: CGAffineTransform);
    fn CGContextDrawPDFPage(context: *mut c_void, page: *mut c_void);
    fn CGContextRelease(context: *mut c_void);
}

struct Document(NonNull<c_void>);

impl Drop for Document {
    fn drop(&mut self) {
        unsafe { CGPDFDocumentRelease(self.0.as_ptr()) };
    }
}

impl Document {
    fn page(
        &self,
        number: usize,
        budget: &mut u64,
        dimensions: fn(u32, u32) -> io::Result<u64>,
    ) -> io::Result<DynamicImage> {
        let page = unsafe { CGPDFDocumentGetPage(self.0.as_ptr(), number) };
        if page.is_null() {
            return Err(ErrorKind::InvalidData.into());
        }
        let bounds = unsafe { CGPDFPageGetBoxRect(page, CROP_BOX) };
        let mut width = (bounds.size.width * 2.).ceil() as u32;
        let mut height = (bounds.size.height * 2.).ceil() as u32;
        if unsafe { CGPDFPageGetRotationAngle(page) }.rem_euclid(180) == 90 {
            std::mem::swap(&mut width, &mut height);
        }
        let pixels = dimensions(width, height)?;
        *budget = budget.checked_sub(pixels).ok_or(ErrorKind::FileTooLarge)?;
        let rect = CGRect::new(
            CGPoint::new(0., 0.),
            CGSize::new(f64::from(width), f64::from(height)),
        );
        let transform = unsafe { CGPDFPageGetDrawingTransform(page, CROP_BOX, rect, 0, true) };
        let CGAffineTransform { a, b, c, d, tx, ty } = transform;
        if ![a, b, c, d, tx, ty].into_iter().all(f64::is_finite) {
            return Err(ErrorKind::InvalidData.into());
        }
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
            .ok_or(ErrorKind::Unsupported)?;
        let mut buffer = vec![255; pixels as usize * 4];
        unsafe {
            let context = CGBitmapContextCreate(
                buffer.as_mut_ptr().cast(),
                width as usize,
                height as usize,
                8,
                width as usize * 4,
                std::ptr::from_ref(&*space).cast_mut().cast(),
                CGImageAlphaInfo::PremultipliedLast.0,
            );
            if context.is_null() {
                return Err(ErrorKind::InvalidData.into());
            }
            CGContextConcatCTM(context, transform);
            CGContextDrawPDFPage(context, page);
            CGContextRelease(context);
        }
        let image = RgbaImage::from_raw(width, height, buffer).ok_or(ErrorKind::InvalidData)?;
        Ok(DynamicImage::ImageRgba8(image))
    }
}

pub(crate) fn render(
    bytes: &[u8],
    dimensions: fn(u32, u32) -> io::Result<u64>,
    mut emit: impl FnMut(DynamicImage) -> io::Result<()>,
) -> io::Result<()> {
    if bytes.len() < 32
        || !bytes.starts_with(b"%PDF-")
        || !bytes.trim_ascii_end().ends_with(b"%%EOF")
    {
        return Err(ErrorKind::InvalidData.into());
    }
    let data = CFData::from_bytes(bytes);
    let provider = CGDataProvider::with_cf_data(Some(&data)).ok_or(ErrorKind::InvalidData)?;
    let raw = unsafe { CGPDFDocumentCreateWithProvider(&provider) };
    let document = Document(NonNull::new(raw).ok_or(ErrorKind::InvalidData)?);
    if unsafe { CGPDFDocumentIsEncrypted(raw) } {
        return Err(ErrorKind::Unsupported.into());
    }
    let count = unsafe { CGPDFDocumentGetNumberOfPages(raw) };
    if count == 0 {
        return Err(ErrorKind::InvalidData.into());
    }
    if count > MAX_PAGES {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut budget = PIXEL_BUDGET;
    for page in 1..=count {
        emit(document.page(page, &mut budget, dimensions)?)?;
    }
    Ok(())
}
