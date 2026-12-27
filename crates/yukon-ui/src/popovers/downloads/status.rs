use super::{Download, DownloadFailureReason, DownloadState};

pub fn human_bytes(bytes: f64) -> String {
    let (number, unit) = byte_parts(bytes);
    if unit.is_empty() {
        return number;
    }
    format!("{number} {unit}")
}

pub(crate) fn byte_parts(bytes: f64) -> (String, &'static str) {
    size_parts(bytes, false)
}

pub(crate) fn file_size_parts(bytes: f64) -> (String, &'static str) {
    size_parts(bytes, true)
}

fn size_parts(bytes: f64, detailed: bool) -> (String, &'static str) {
    if !bytes.is_finite() || bytes < 0.0 {
        return (String::new(), "");
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < units.len() {
        value /= 1000.0;
        unit += 1;
    }
    let mut number = if detailed && unit >= 2 && value < 100.0 {
        format!("{value:.1}").trim_end_matches(".0").to_owned()
    } else if value < 10.0 && unit > 0 {
        format!("{value:.1}")
    } else {
        value.round().to_string()
    };
    if crate::i18n::active() == crate::i18n::Locale::Russian {
        number = number.replace('.', ",");
    }
    (number, crate::i18n::t(units[unit]))
}

pub fn awaits_keep(download: &Download) -> bool {
    download.state == DownloadState::Downloading && download.dangerous == Some(true)
}

pub fn danger_warning(download: &Download, short: bool) -> &'static str {
    crate::i18n::t(match (download.url.starts_with("http:"), short) {
        (true, true) => "Blocked: not secure",
        (true, false) => "Insecure download blocked",
        (false, true) => "Blocked: unsafe file type",
        (false, false) => "This type of file can harm your computer",
    })
}

pub fn status_line(download: &Download, exists: bool) -> String {
    use crate::i18n::{t, tf};
    match download.state {
        DownloadState::Finished if exists => human_bytes(if download.total > 0.0 {
            download.total
        } else {
            download.received
        }),
        DownloadState::Finished => t("Deleted").to_owned(),
        DownloadState::Failed => {
            use DownloadFailureReason::*;
            t(match download.failure_reason {
                Some(AccessDenied) => "Failed — Permission denied",
                Some(DiskFull) => "Failed — Disk full",
                Some(PathTooLong) => "Failed — Path too long",
                Some(InvalidPath) => "Failed — Invalid path",
                Some(FileTooLarge) => "Failed — File too large",
                Some(File) => "Failed — File error",
                Some(Blocked) => "Failed — Blocked",
                Some(Network) => "Failed — Network error",
                Some(Server) => "Failed — Server error",
                Some(Transient) => "Failed — Try again",
                None => "Failed to Download",
            })
            .to_owned()
        }
        DownloadState::Cancelled => t("Canceled").to_owned(),
        DownloadState::Downloading if awaits_keep(download) => {
            danger_warning(download, false).to_owned()
        }
        DownloadState::Downloading => {
            let progress = if download.total > 0.0 {
                tf(
                    "{received} of {total}",
                    &[
                        ("received", &human_bytes(download.received)),
                        ("total", &human_bytes(download.total)),
                    ],
                )
            } else {
                human_bytes(download.received)
            };
            if download.paused {
                return format!("{progress} — {}", t("Paused"));
            }
            if download.speed <= 0.0 {
                return progress;
            }
            let speed = tf("{speed}/s", &[("speed", &human_bytes(download.speed))]);
            let with_speed = format!("{progress}, {speed}");
            if download.total > 0.0 {
                format!(
                    "{with_speed} — {}",
                    crate::pages::downloads::format_duration(
                        (download.total - download.received) / download.speed
                    )
                )
            } else {
                with_speed
            }
        }
    }
}
