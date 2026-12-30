use std::io::{self, ErrorKind};
use std::path::Path;

use yukon_state::downloads::{Download, DownloadState, download_visible_in};
use yukon_state::{BrowserState, ProfileId, WindowId};
use yukon_ui::i18n::{t, tf};

use super::{Origin, Panel, Row, Tool};
use crate::coordinator::AppCoordinator;
use codec::{Format, PDF_INPUT};
use files::DownloadInput;

mod codec;
mod files;
#[cfg(test)]
mod io_tests;
mod platform;
#[cfg(test)]
mod tests;

const PAGE: usize = 20;

#[derive(Default)]
pub(super) struct State;

fn eligible(state: &BrowserState, window: &WindowId, row: &Download) -> Option<Format> {
    if row.is_private()
        || row.state != DownloadState::Finished
        || row.dangerous == Some(true)
        || row.staging.is_some()
        || !download_visible_in(state, row, window)
        || row.path.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return None;
    }
    let path = Path::new(&row.path);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let mime = row.mime_type.split(';').next()?.trim().to_ascii_lowercase();
    let generic = matches!(
        mime.as_str(),
        "" | "application/octet-stream" | "binary/octet-stream"
    );
    let format = match ext.as_str() {
        "png" if generic || matches!(mime.as_str(), "image/png" | "image/x-png") => Format::Png,
        "jpg" | "jpeg"
            if generic || matches!(mime.as_str(), "image/jpeg" | "image/jpg" | "image/pjpeg") =>
        {
            Format::Jpeg
        }
        "webp" if generic || mime == "image/webp" => Format::Webp,
        "pdf" if generic || mime == "application/pdf" => Format::Pdf,
        _ => return None,
    };
    path.is_absolute().then_some(format)
}

fn error_message(error: &io::Error) -> &'static str {
    match error.kind() {
        ErrorKind::FileTooLarge => {
            t("Limit reached. Use a file up to 32 MB, 16 MP per image and 64 PDF pages.")
        }
        ErrorKind::Unsupported => t("Animated images and protected PDFs cannot be converted."),
        ErrorKind::InvalidData => t("The file is damaged or its contents do not match its format."),
        ErrorKind::NotFound | ErrorKind::InvalidInput => {
            t("The download changed or is no longer available.")
        }
        ErrorKind::WouldBlock => t("Another conversion is in progress."),
        _ => t("Could not read the file or save a copy. Check permissions and free space."),
    }
}

fn choice(row: &Download, from: Format) -> io::Result<Row> {
    let source = DownloadInput::from_download(row)?;
    let signature = source.signature(row)?;
    let mut entry = Row::new(
        source.name,
        Path::new(&row.path)
            .parent()
            .and_then(Path::to_str)
            .unwrap_or_default(),
    );
    for to in Format::ALL {
        if to != from {
            entry = entry.button(
                to.label(),
                format!("{}:{signature}:{}", to.extension(), row.id),
            );
        }
    }
    Ok(entry)
}

fn completed_downloads(state: &BrowserState, window: &WindowId, page: usize) -> Panel {
    let mut rows = state
        .downloads
        .items()
        .iter()
        .filter_map(|row| eligible(state, window, row).map(|from| (row, from)))
        .skip(page.saturating_mul(PAGE));
    let mut panel = Panel::new(t(
        "Choose a format to save a copy beside the original. Each PDF page becomes a separate image.",
    ));
    for (row, from) in rows.by_ref().take(PAGE) {
        let name = Path::new(&row.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let entry = if from == Format::Pdf && !PDF_INPUT {
            Row::new(name, t("Converting PDF pages to images requires macOS."))
        } else {
            choice(row, from).unwrap_or_else(|error| Row::new(name, error_message(&error)))
        };
        panel.rows.push(entry);
    }
    if panel.rows.is_empty() {
        panel.message =
            t("No completed PNG, JPEG, WebP or PDF downloads in this profile.").to_owned();
    }
    let mut nav = Row::new("", "");
    if page > 0 {
        nav = nav.button(t("Previous"), format!("page:{}", page - 1));
    }
    if rows.next().is_some() {
        nav = nav.button(t("Next"), format!("page:{}", page + 1));
    }
    if !nav.buttons.is_empty() {
        panel.rows.push(nav);
    }
    panel
}

fn result(message: &str, name: &str, detail: &str) -> Panel {
    let mut panel = Panel::new(message);
    panel
        .rows
        .push(Row::new(name, detail).button(t("All downloads"), ""));
    panel
}

fn handle(
    app: &AppCoordinator,
    origin: &Origin,
    generation: u64,
    action: &str,
) -> io::Result<Panel> {
    let state = app.shown_state();
    if generation != app.fieldkit.generation() || !super::valid(&state, origin) {
        return Err(ErrorKind::NotFound.into());
    }
    let window = &origin.window;
    if action.is_empty() {
        return Ok(completed_downloads(&state, window, 0));
    }
    if let Some(raw) = action.strip_prefix("page:") {
        let page = raw.parse::<usize>().map_err(|_| ErrorKind::InvalidInput)?;
        return Ok(completed_downloads(&state, window, page));
    }
    let (ext, rest) = action.split_once(':').ok_or(ErrorKind::InvalidInput)?;
    let (signature, id) = rest.split_once(':').ok_or(ErrorKind::InvalidInput)?;
    let to = Format::ALL
        .into_iter()
        .find(|f| f.extension() == ext)
        .ok_or(ErrorKind::InvalidInput)?;
    let row = state.downloads.get(id).ok_or(ErrorKind::NotFound)?;
    let from = eligible(&state, window, row).ok_or(ErrorKind::NotFound)?;
    if from == to || (from == Format::Pdf && !PDF_INPUT) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let _guard = app
        .fieldkit
        .convert
        .try_lock()
        .ok_or(ErrorKind::WouldBlock)?;
    let source = DownloadInput::from_download(row)?;
    if source.signature(row)? != signature {
        return Err(ErrorKind::NotFound.into());
    }
    let (name, count) = source.save(from, to, || {
        let now = app.shown_state();
        generation == app.fieldkit.generation()
            && super::valid(&now, origin)
            && now.downloads.get(id) == Some(row)
            && eligible(&now, window, row) == Some(from)
    })?;
    let message = if count == 1 {
        t("Saved a copy beside the original.").to_owned()
    } else {
        tf(
            "Saved {count} pages in a new folder beside the original.",
            &[("count", &count.to_string())],
        )
    };
    let folder = Path::new(&row.path)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or_default();
    Ok(result(&message, &name, folder))
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _: Tool,
    action: &str,
    _: &str,
) -> Panel {
    let Some(tab) = app
        .shown_state()
        .active_tab(window.as_str())
        .map(|tab| tab.id.clone())
    else {
        return Panel::new(t("Reopen this tool from the compass."));
    };
    let origin = Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab,
    };
    let generation = app.fieldkit.generation();
    let locale = yukon_ui::i18n::active();
    let weak = app.weak();
    let action = action.to_owned();
    let reply = crate::counted::prepare_in_background(
        app.background_executor.get(),
        "convert-download",
        move || {
            let app = weak.upgrade().ok_or(ErrorKind::NotFound)?;
            yukon_ui::i18n::with_locale(locale, || handle(&app, &origin, generation, &action))
        },
    )
    .await;
    match reply {
        Ok(Ok(panel)) => panel,
        Ok(Err(error)) => result(error_message(&error), "", ""),
        Err(_) => result(t("Could not start the converter."), "", ""),
    }
}
