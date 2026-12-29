use std::io;
use std::sync::Arc;

use parking_lot::Mutex;
use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool, timeline};
use crate::coordinator::AppCoordinator;
use workbench::Workbench;

mod archive;
mod codec;
#[cfg(test)]
mod tests;
mod window;
mod workbench;

#[derive(Default)]
pub(super) struct State {
    disk: Arc<Mutex<()>>,
}

async fn disk<T: Send + 'static>(
    app: &AppCoordinator,
    profile: &ProfileId,
    job: impl FnOnce(&Folder, &str) -> io::Result<T> + Send + 'static,
) -> Result<T, &'static str> {
    let unavailable = t("Could not access saved workbenches.");
    let root = app.config.data_dir.clone().ok_or(unavailable)?;
    let current = app.store().snapshot();
    let owner = current
        .profiles
        .get(profile)
        .and_then(|p| archive::key(profile, p.created_at).ok())
        .ok_or(unavailable)?;
    let guard = app.fieldkit.benches.lock().disk.clone();
    let locale = yukon_ui::i18n::active();
    crate::counted::prepare_in_background(app.background_executor.get(), "workbenches", move || {
        let _guard = guard.lock();
        yukon_ui::i18n::with_locale(locale, || job(&archive::open(&root, &owner)?, &owner))
    })
    .await
    .map_err(|_| unavailable)?
    .map_err(|e| match e.kind() {
        io::ErrorKind::StorageFull => t("Delete an older workbench or free up disk space."),
        io::ErrorKind::NotFound => t("This workbench no longer exists."),
        io::ErrorKind::FileTooLarge => t("This workbench exceeds the 2 MB limit."),
        io::ErrorKind::InvalidData => t("This workbench is damaged or uses an unsupported format."),
        _ => unavailable,
    })
}

impl Workbench {
    fn summary(&self) -> String {
        let date = jiff::Timestamp::from_millisecond(self.at)
            .map(|at| {
                at.to_zoned_datetime(jiff::tz::TimeZone::system())
                    .strftime("%d.%m.%Y  %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        format!(
            "{} {}  ·  {} {}  ·  {date}",
            t("Windows"),
            self.windows.len(),
            t("Tabs"),
            self.tab_count()
        )
    }

    fn preview(&self, id: Uuid) -> Panel {
        let mut panel = Panel::new(t(
            "Restoring opens new windows and leaves current tabs in place.",
        ));
        panel.rows.push(
            Row::new(self.name.clone(), self.summary())
                .button(t("Restore windows"), format!("open:{id}"))
                .button(t("All workbenches"), ""),
        );
        for (index, window) in self.windows.iter().enumerate() {
            let geometry = window
                .frame
                .map(|frame| {
                    format!(
                        "{:.0} × {:.0}  ·  ({:.0}, {:.0})  ·  ",
                        frame.width, frame.height, frame.x, frame.y
                    )
                })
                .unwrap_or_default();
            let marker = if index == self.focused { "●  " } else { "" };
            panel.rows.push(Row::new(
                format!("{marker}{} {}", t("Window"), index + 1),
                format!(
                    "{geometry}{} {}  ·  {} {}",
                    t("Groups"),
                    window.layout.groups.len(),
                    t("Split views"),
                    window.layout.splits.len()
                ),
            ));
            let pages = &window.layout.tabs;
            for (i, tab) in pages.iter().enumerate() {
                let marker = if Some(i) == window.layout.active {
                    "●"
                } else {
                    "○"
                };
                let title = tab.custom_title.as_deref().unwrap_or(&tab.title);
                let title = if title.is_empty() {
                    tab.url.as_str()
                } else {
                    title
                };
                let detail = tab.url.chars().take(180).collect::<String>();
                panel
                    .rows
                    .push(Row::new(format!("{marker}  {title}"), detail).depth(1));
            }
        }
        panel
    }
}

fn library(folder: &Folder, owner: &str, message: &str) -> io::Result<Panel> {
    let mut panel = Panel::new(message);
    for id in archive::list(folder)? {
        let row = match archive::read(folder, owner, id) {
            Ok(bench) => Row::new(bench.name.clone(), bench.summary())
                .button(t("Preview"), format!("show:{id}"))
                .button(t("Restore windows"), format!("open:{id}")),
            Err(_) => Row::new(t("Unreadable workbench"), id.to_string()),
        };
        panel
            .rows
            .push(row.button(t("Delete"), format!("remove:{id}")));
    }
    Ok(panel)
}

async fn handle(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    action: &str,
    input: &str,
) -> Result<Panel, &'static str> {
    if action == "save" {
        crate::window_frames::flush_all();
        let bench = Workbench::capture(app, profile, input, yukon_state::store::now_ms())?;
        return disk(app, profile, move |folder, owner| {
            let id = archive::save(folder, owner, &bench)?;
            let mut panel = bench.preview(id);
            panel.message = t("Workbench saved on this device.").into();
            Ok(panel)
        })
        .await;
    }
    if action.is_empty() {
        return disk(app, profile, |folder, owner| {
            let message = t("Save web pages from every window in this profile. Private pages and sensitive links are excluded.");
            library(folder, owner, message)
        }).await;
    }
    let invalid = || t("This workbench no longer exists.");
    let (verb, raw) = action.split_once(':').ok_or_else(invalid)?;
    let id = Uuid::parse_str(raw).map_err(|_| invalid())?;
    match verb {
        "show" => {
            disk(app, profile, move |folder, owner| {
                Ok(archive::read(folder, owner, id)?.preview(id))
            })
            .await
        }
        "open" => {
            let origin = app
                .shown_state()
                .active_tab(window.as_str())
                .ok_or_else(invalid)?
                .id
                .clone();
            let bench = disk(app, profile, move |folder, owner| {
                archive::read(folder, owner, id)
            })
            .await?;
            if app.holds_windows()
                || bench
                    .restore(app.store(), window, &origin, profile)
                    .is_err()
            {
                return Err(t(
                    "Could not restore this workbench. Your windows are unchanged.",
                ));
            }
            let mut panel = Panel::new(t(
                "Restored in new windows. Your original tabs are still open.",
            ));
            panel
                .rows
                .push(Row::new(t("Workbenches"), "").button(t("All workbenches"), ""));
            Ok(panel)
        }
        "remove" => {
            disk(app, profile, move |folder, owner| {
                let name = archive::read(folder, owner, id)
                    .map(|bench| bench.name)
                    .unwrap_or_else(|_| id.to_string());
                let mut panel = Panel::new(t(
                    "Delete this saved workbench? Open windows will stay open.",
                ));
                panel.rows.push(
                    Row::new(name, "")
                        .button(t("Cancel"), "")
                        .button(t("Delete workbench"), format!("delete:{id}")),
                );
                Ok(panel)
            })
            .await
        }
        "delete" => {
            disk(app, profile, move |folder, owner| {
                archive::delete(folder, id)?;
                library(folder, owner, t("Workbench deleted."))
            })
            .await
        }
        _ => Err(invalid()),
    }
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    handle(app, window, profile, action, input)
        .await
        .unwrap_or_else(|message| {
            let mut panel = Panel::new(message);
            if !action.is_empty() {
                panel
                    .rows
                    .push(Row::new(t("Workbenches"), "").button(t("All workbenches"), ""));
            }
            panel
        })
}
