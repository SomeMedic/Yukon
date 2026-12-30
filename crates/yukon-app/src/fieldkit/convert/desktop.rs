use std::io;

pub(crate) const MAX_PAGES: usize = 0;

pub(crate) fn render(
    _: &[u8],
    _: fn(u32, u32) -> io::Result<u64>,
    _: impl FnMut(image::DynamicImage) -> io::Result<()>,
) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
