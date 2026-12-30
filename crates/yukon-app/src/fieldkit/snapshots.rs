use std::io;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_engine::{EngineProfileId, EngineTabId};
use yukon_fs::beneath::Folder;
use yukon_state::tabs::Tab;
use yukon_state::{ProfileId, WindowId};
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};

mod archive;
mod reader;
#[cfg(test)]
mod tests;

const LIST_PAGE: usize = 8;
const WORLD: PageWorld = PageWorld {
    name: "yukon-offline-snapshots",
    deadline: Duration::from_secs(4),
};
const CAPTURE: &str = include_str!("snapshots/capture.js");

#[derive(Default)]
pub(super) struct State {
    disk: Arc<Mutex<()>>,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u8,
    at: i64,
    page: String,
    url: String,
    title: String,
    text: String,
    truncated: bool,
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn source_id(tab: &Tab) -> String {
    digest(&format!(
        "{}:{}:{}:{}",
        tab.id.as_str().len(),
        tab.id,
        tab.page.nav_seq,
        tab.url
    ))
}

fn eligible(tab: &Tab, window: &WindowId, profile: &ProfileId) -> bool {
    !tab.is_incognito()
        && tab.window_id == *window
        && tab.profile_id == *profile
        && !tab.live.peek
        && !tab.live.discarded
        && tab.page.has_page()
        && safe_url(&tab.url)
}

fn address(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

fn title(tab: &Tab) -> String {
    let name = tab.title.trim();
    let text = if name.is_empty() || name.contains(&tab.url) || name.starts_with("http") {
        address(&tab.url)
    } else {
        name
    };
    text.chars().filter(|c| !c.is_control()).take(160).collect()
}

fn from_page(tab: &Tab, value: &serde_json::Value, now: i64) -> Option<Snapshot> {
    if tab.is_incognito() || !safe_url(&tab.url) || value.get("url")?.as_str()? != tab.url {
        return None;
    }
    let text = value.get("text")?.as_str()?.trim();
    if text.is_empty() || text.len() > archive::MAX_TEXT {
        return None;
    }
    Some(Snapshot {
        version: archive::SCHEMA,
        at: now,
        page: digest(&tab.url),
        title: title(tab),
        url: address(&tab.url).to_owned(),
        text: text.to_owned(),
        truncated: value.get("truncated")?.as_bool()?,
    })
}

fn document(app: &AppCoordinator, tab: &Tab) -> Option<(EngineTabId, EngineProfileId, u64)> {
    let target = app.engine_tab(&tab.id)?;
    let owner = app.engine_profile(&tab.profile_id)?;
    let engine = app.engine()?;
    let info = engine.tab_info(target).ok()?;
    let identity = engine.profile_info(owner).ok()?;
    if identity.off_the_record
        || identity.destroyed
        || info.profile != Some(owner)
        || info.closed
        || info.discarded
        || info.frozen
        || (!info.committed_url.is_empty() && info.committed_url != tab.url)
    {
        return None;
    }
    let generation = app.bridge.lock().readers.document(&tab.id);
    Some((target, owner, generation))
}

async fn capture(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tab: &Tab,
) -> Option<Snapshot> {
    if !eligible(tab, window, profile) {
        return None;
    }
    let engine = app.engine()?;
    let before = document(app, tab)?;
    let (value, _) = evaluate_in_world(engine.as_ref(), before.0, None, WORLD, CAPTURE).await;
    let state = app.store.snapshot();
    let current = state.tab(tab.id.as_str())?;
    if state.window(window.as_str())?.profile_id != *profile
        || !eligible(current, window, profile)
        || current.profile_generation != tab.profile_generation
        || current.url != tab.url
        || current.page.nav_seq != tab.page.nav_seq
        || document(app, current)? != before
    {
        return None;
    }
    from_page(current, &value?, yukon_state::store::now_ms())
}

async fn disk<T: Send + 'static>(
    app: &AppCoordinator,
    profile: &ProfileId,
    job: impl FnOnce(&Folder) -> io::Result<T> + Send + 'static,
) -> Result<T, &'static str> {
    let unavailable = t("Could not access the snapshot library.");
    let root = app.config.data_dir.clone().ok_or(unavailable)?;
    let state = app.store.snapshot();
    let owner = state.profile(profile.as_str()).ok_or(unavailable)?.clone();
    let locale = yukon_ui::i18n::active();
    let guard = app.fieldkit.snapshots.lock().disk.clone();
    crate::counted::prepare_in_background(app.background_executor.get(), "snapshots", move || {
        let _guard = guard.lock();
        yukon_ui::i18n::with_locale(locale, || {
            job(&archive::open(&root, &owner.id, owner.created_at)?)
        })
    })
    .await
    .map_err(|_| unavailable)?
    .map_err(|error| match error.kind() {
        io::ErrorKind::StorageFull => {
            t("No space for another snapshot. Delete an older copy or free up disk space.")
        }
        io::ErrorKind::NotFound => t("This snapshot is no longer available."),
        _ => unavailable,
    })
}

fn sources(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    panel: &mut Panel,
    page: usize,
) {
    let state = app.store.snapshot();
    let mut tabs = state.view_tabs(window.as_str(), Some(profile));
    tabs.retain(|tab| eligible(tab, window, profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let page = page.min(tabs.len().saturating_sub(1) / LIST_PAGE);
    panel.rows.push(reader::pager(
        t("Open tabs"),
        "tabs",
        page,
        tabs.len().div_ceil(LIST_PAGE),
    ));
    if tabs.is_empty() {
        panel.rows.push(Row::new(
            t("Open a website in this window to save its text."),
            "",
        ));
    }
    for tab in tabs.into_iter().skip(page * LIST_PAGE).take(LIST_PAGE) {
        panel.rows.push(
            Row::new(title(tab), address(&tab.url))
                .button(t("Save snapshot"), format!("save:{}", source_id(tab))),
        );
    }
}

pub(super) fn summaries(
    root: &std::path::Path,
    profile: &ProfileId,
    created: i64,
) -> io::Result<(Vec<super::spatial::Saved>, bool)> {
    let folder = match archive::existing(root, profile, created) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), false)),
        other => other?,
    };
    let ids = archive::list(&folder)?;
    let total = ids.len();
    let mut items = Vec::new();
    for id in ids.into_iter().take(archive::MAX_RECORDS) {
        if let Ok(copy) = archive::read(&folder, id)
            && let Ok(url) = url::Url::parse(&copy.url)
        {
            items.push(super::spatial::Saved {
                title: copy.title,
                site: url.origin().ascii_serialization(),
                reference: super::spatial::Reference::Snapshot(id),
            });
        }
    }
    let partial = items.len() != total;
    Ok((items, partial))
}

fn library(folder: &Folder, page: usize) -> io::Result<Panel> {
    let ids = archive::list(folder)?;
    let page = page.min(ids.len().saturating_sub(1) / LIST_PAGE);
    let mut panel = Panel::new(t(
        "Save a text copy for offline reading. Forms and editable fields are skipped.",
    ));
    panel.rows.push(reader::pager(
        t("Saved snapshots"),
        "saved",
        page,
        ids.len().div_ceil(LIST_PAGE),
    ));
    if ids.is_empty() {
        panel.rows.push(Row::new(t("No saved snapshots yet."), ""));
    }
    for id in ids.into_iter().skip(page * LIST_PAGE).take(LIST_PAGE) {
        let entry = match archive::read(folder, id) {
            Ok(copy) => reader::header(&copy)
                .button(t("Read offline"), format!("read:{id}:0"))
                .button(t("Compare"), format!("compare:{id}:0")),
            Err(_) => Row::new(t("Unreadable snapshot"), id.to_string()),
        };
        panel
            .rows
            .push(entry.button(t("Delete"), format!("remove:{id}")));
    }
    Ok(panel)
}

fn invalid() -> &'static str {
    t("The page changed. Go back and select it again.")
}

async fn handle(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    action: &str,
) -> Result<Panel, &'static str> {
    let mut saved_page = 0;
    let mut tabs_page = 0;
    let mut deleted = false;
    let no_text = t("Could not read this page. Open the tab and let it finish loading.");
    let parts = action.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        [""] => {}
        ["saved", page] => saved_page = page.parse().map_err(|_| invalid())?,
        ["tabs", page] => tabs_page = page.parse().map_err(|_| invalid())?,
        ["save", key] => {
            let state = app.store.snapshot();
            let tab = state
                .view_tabs(window.as_str(), Some(profile))
                .into_iter()
                .find(|tab| eligible(tab, window, profile) && source_id(tab) == *key)
                .ok_or_else(invalid)?;
            let copy = capture(app, window, profile, tab).await.ok_or(no_text)?;
            return disk(app, profile, move |folder| {
                let id = archive::save(folder, &copy)?;
                Ok(reader::read(id, &copy, 0, t("Snapshot saved.")))
            })
            .await;
        }
        ["read" | "compare", id, page] => {
            let id = Uuid::parse_str(id).map_err(|_| invalid())?;
            let page = page.parse().map_err(|_| invalid())?;
            let copy = disk(app, profile, move |folder| archive::read(folder, id)).await?;
            if parts[0] == "read" {
                return Ok(reader::read(id, &copy, page, t("Offline snapshot")));
            }
            let state = app.store.snapshot();
            let live = state
                .view_tabs(window.as_str(), Some(profile))
                .into_iter()
                .filter(|tab| eligible(tab, window, profile) && digest(&tab.url) == copy.page)
                .max_by_key(|tab| tab.last_active_at);
            let Some(tab) = live else {
                return Ok(reader::read(
                    id,
                    &copy,
                    0,
                    t("Open the original page in this window to compare it."),
                ));
            };
            let current = capture(app, window, profile, tab).await.ok_or(no_text)?;
            return Ok(reader::compare(id, &copy, &current, page));
        }
        ["remove", id] => {
            let id = Uuid::parse_str(id).map_err(|_| invalid())?;
            let mut panel = Panel::new(t("Delete this offline copy permanently?"));
            let row = disk(app, profile, move |folder| {
                Ok(archive::read(folder, id)
                    .map(|copy| reader::header(&copy))
                    .unwrap_or_else(|_| Row::new(t("Unreadable snapshot"), id.to_string())))
            })
            .await?;
            panel.rows.push(
                row.button(t("Cancel"), "")
                    .button(t("Delete"), format!("delete:{id}")),
            );
            return Ok(panel);
        }
        ["delete", id] => {
            let id = Uuid::parse_str(id).map_err(|_| invalid())?;
            disk(app, profile, move |folder| archive::delete(folder, id)).await?;
            deleted = true;
        }
        _ => return Err(invalid()),
    }
    let mut panel = disk(app, profile, move |folder| library(folder, saved_page)).await?;
    if deleted {
        panel.message = t("Snapshot deleted.").to_owned();
    }
    sources(app, window, profile, &mut panel, tabs_page);
    Ok(panel)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    if profile.is_incognito() {
        return Panel::new(t("Snapshots are unavailable in private windows."));
    }
    handle(app, window, profile, action)
        .await
        .unwrap_or_else(|message| {
            let mut panel = Panel::new(message);
            panel
                .rows
                .push(Row::new(t("Saved snapshots"), "").button(t("Back"), ""));
            panel
        })
}
