mod policy;

use std::path::Path;

use futures::channel::oneshot;
use yukon_state::downloads::{Download, DownloadState, FileIdentity, download_visible_in};
use yukon_state::{BrowserState, WindowId};
use yukon_ui::i18n::{t, tf};

use super::files::regular_file_details;
use crate::coordinator::AppCoordinator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Deny,
    Open(FileIdentity),
    Confirm(FileIdentity),
}

fn inspect(download: &Download) -> Decision {
    let path = Path::new(&download.path);
    if download.state != DownloadState::Finished
        || download.dangerous == Some(true)
        || !path.is_absolute()
    {
        return Decision::Deny;
    }
    let Some((file, executable)) = regular_file_details(path) else {
        return Decision::Deny;
    };
    if download.file.is_some_and(|saved| !saved.same_file(&file)) {
        return Decision::Deny;
    }
    if policy::needs_review(
        &download.path,
        &download.filename,
        &download.mime_type,
        executable,
    ) {
        Decision::Confirm(file)
    } else {
        Decision::Open(file)
    }
}

fn inspect_async(app: &AppCoordinator, download: &Download) -> oneshot::Receiver<Decision> {
    let row = download.clone();
    crate::counted::prepare_in_background(
        app.background_executor.get(),
        "download-check",
        move || inspect(&row),
    )
}

fn visible_window(app: &AppCoordinator, download: &Download) -> Option<WindowId> {
    let state = app.shown_state();
    crate::menu_bridge::focused_window(&state)
        .filter(|window| download_visible_in(&state, download, window))
}

fn question(path: &str) -> yukon_ui::Confirmation {
    yukon_ui::Confirmation {
        title: t("Open a potentially unsafe file?").to_owned(),
        message: tf(
            "Opening this download could run software or change your settings. Continue only if you trust its source.\n\nFile: {name}",
            &[("name", &policy::display_name(path))],
        ),
        confirm: t("Open Anyway").to_owned(),
        destructive: true,
    }
}

fn declined() -> oneshot::Receiver<bool> {
    let (answer, reply) = oneshot::channel();
    let _ = answer.send(false);
    reply
}

struct Request {
    download: Download,
    window: WindowId,
    file: FileIdentity,
}

impl Request {
    fn still_applies(&self, state: &BrowserState, verdict: Decision) -> bool {
        let download = &self.download;
        let Some(current) = state.downloads.get(download.id.as_str()) else {
            return false;
        };
        matches!(verdict, Decision::Open(file) | Decision::Confirm(file) if file == self.file)
            && current.state == DownloadState::Finished
            && current.dangerous != Some(true)
            && current.file.is_none_or(|file| file.same_file(&self.file))
            && current.path == download.path
            && current.start_time == download.start_time
            && current.profile == download.profile
            && current.off_the_record == download.off_the_record
            && current.filename == download.filename
            && current.mime_type == download.mime_type
            && download_visible_in(state, current, &self.window)
    }

    fn valid_in(&self, app: &AppCoordinator, verdict: Decision) -> bool {
        app.focused_window().as_ref() == Some(&self.window)
            && self.still_applies(&app.shown_state(), verdict)
    }
}

impl AppCoordinator {
    pub fn open_download_file(&self, path: &str) -> oneshot::Receiver<bool> {
        let state = self.shown_state();
        let row = state
            .downloads
            .items()
            .iter()
            .find(|row| row.path == path && visible_window(self, row).is_some());
        row.map_or_else(declined, |download| self.request_download_open(download))
    }

    pub(crate) fn open_download_from_control(
        &self,
        download: &Download,
    ) -> impl Future<Output = Option<bool>> + use<> {
        self.checked_download_open(download, false)
    }

    pub(super) fn request_download_open(&self, download: &Download) -> oneshot::Receiver<bool> {
        let opening = self.checked_download_open(download, true);
        let (answer, reply) = oneshot::channel();
        self.spawn_under(crate::counted::token(), async move {
            let _ = answer.send(opening.await.unwrap_or(false));
        });
        reply
    }

    fn checked_download_open(
        &self,
        download: &Download,
        allow_prompt: bool,
    ) -> impl Future<Output = Option<bool>> + use<> {
        let pending = (!self.config().background)
            .then(|| visible_window(self, download))
            .flatten()
            .map(|window| (window, inspect_async(self, download)));
        let weak = self.weak();
        let download = download.clone();
        async move {
            let (window, pending) = pending?;
            let first = pending.await.ok()?;
            let file = match first {
                Decision::Open(file) => file,
                Decision::Confirm(file) if allow_prompt => file,
                Decision::Confirm(_) => return None,
                Decision::Deny => return Some(false),
            };
            let request = Request {
                download,
                window,
                file,
            };
            let app = weak.upgrade()?;
            if !request.valid_in(&app, first) {
                return None;
            }
            if let Decision::Confirm(_) = first {
                let answer = app.ask_in_window(&request.window, question(&request.download.path));
                drop(app);
                if !answer.await.ok()? {
                    return None;
                }
                let app = weak.upgrade()?;
                if !request.valid_in(&app, first) {
                    return None;
                }
                let next = inspect_async(&app, &request.download);
                drop(app);
                let checked = next.await.ok()?;
                if checked != first || !request.valid_in(weak.upgrade()?.as_ref(), checked) {
                    return None;
                }
            }
            weak.upgrade()?
                .launch_download(&request.download.path)
                .await
                .ok()
        }
    }
}

#[cfg(test)]
mod tests;
