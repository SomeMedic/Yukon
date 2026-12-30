use crate::coordinator::AppCoordinator;
use image::{ImageFormat, ImageReader};
use std::io::Cursor;
use tokio::sync::Semaphore;
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;
use yukon_ui::window::capture::CaptureShown;

#[cfg(test)]
mod tests;

pub(crate) type Reader = fn(&[u8]) -> Option<String>;

static QUEUE: Semaphore = Semaphore::const_new(2);
static READER: Semaphore = Semaphore::const_new(1);
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_TEXT: usize = 32 * 1024;

fn source(
    state: &BrowserState,
    shown: Option<&CaptureShown>,
    window: &WindowId,
    tab: &TabId,
    frame: u64,
) -> Option<(ProfileId, u64)> {
    let active = state.active_tab(window.as_str())?;
    let host = state.window(window.as_str())?;
    let shown = shown?;
    let (width, height) = shown.picture_points;
    if &active.id != tab
        || active.is_incognito()
        || active.live.loading
        || active.live.discarded
        || active.live.peek
        || host.kind != WindowKind::Main
        || host.profile_id != active.profile_id
        || !shown.current
        || shown.frame != frame
        || &shown.tab != tab
        || shown.picture.as_ref()?.frame_count() != 1
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.
        || height <= 0.
    {
        return None;
    }
    Some((active.profile_id.clone(), active.page.navigation_seq()?))
}

fn bounded(png: &[u8]) -> bool {
    png.len() <= MAX_BYTES
        && ImageReader::with_format(Cursor::new(png), ImageFormat::Png)
            .into_dimensions()
            .is_ok_and(|(w, h)| (1..=MAX_PIXELS).contains(&(u64::from(w) * u64::from(h))))
}

pub(crate) async fn recognize(
    app: &AppCoordinator,
    window: &WindowId,
    tab: &TabId,
    frame: u64,
    png: Vec<u8>,
) -> Result<String, &'static str> {
    let read = crate::platform::ocr::reader()?;
    let current = || {
        source(
            &app.store().snapshot(),
            app.capture_shown_in(window).as_ref(),
            window,
            tab,
            frame,
        )
        .map(|source| (source, app.fieldkit.generation()))
    };
    let stale = t("The selected frame is no longer available.");
    let original = current().ok_or(stale)?;
    let verify = || {
        (current().as_ref() == Some(&original))
            .then_some(())
            .ok_or(stale)
    };
    if png.len() > MAX_BYTES {
        return Err(t("Select a smaller area to recognize text."));
    }
    let busy = t("Text recognition is busy. Try again shortly.");
    let queued = QUEUE.try_acquire().map_err(|_| busy)?;
    let running = READER.acquire().await.map_err(|_| busy)?;
    verify()?;
    let failed = t("Could not recognize text on this device.");
    let result = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "recognize-text",
        move || {
            let _slot = (queued, running);
            bounded(&png).then(|| read(&png))
        },
    )
    .await
    .map_err(|_| failed)?;
    verify()?;
    let smaller = t("Select a smaller area to recognize text.");
    let text = result.ok_or(smaller)?.ok_or(failed)?;
    (text.len() <= MAX_TEXT).then_some(text).ok_or(smaller)
}
