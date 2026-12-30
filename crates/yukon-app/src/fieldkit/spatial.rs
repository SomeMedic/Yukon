use std::collections::HashSet;
use std::path::Path;

use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{Action, BrowserState, ProfileId, TabId};
use yukon_ui::fieldkit::{SpatialItem, SpatialKind};
use yukon_ui::i18n::t;

use super::{Panel, Request, Row, WindowKind, notes, safe_url, snapshots, valid};
use crate::coordinator::{AppCoordinator, ShellEffect};

#[cfg(test)]
mod tests;

pub(super) enum Reference {
    Snapshot(Uuid),
    Note(Uuid),
}

pub(super) struct Saved {
    pub(super) title: String,
    pub(super) site: String,
    pub(super) reference: Reference,
}

#[derive(Default)]
struct Library {
    items: Vec<Saved>,
    partial: bool,
}

impl Library {
    fn read(root: &Path, state: &BrowserState, profile: &ProfileId) -> Self {
        let Some(owner) = state.profiles.get(profile) else {
            return Self::default();
        };
        let (mut items, mut partial) = snapshots::summaries(root, profile, owner.created_at)
            .unwrap_or_else(|_| (Vec::new(), true));
        match notes::summaries(root, state, profile) {
            Ok(notes) => items.extend(notes),
            Err(_) => partial = true,
        }
        Self { items, partial }
    }
}

fn label(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(140)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn title(raw: &str, fallback: &str) -> String {
    let name = label(raw);
    if name.is_empty() || name.contains("://") || name.contains(['?', '#']) {
        label(fallback)
    } else {
        name
    }
}

fn blocked_sites(state: &BrowserState, profile: &ProfileId) -> HashSet<String> {
    state
        .saved_windows()
        .filter(|w| w.kind == WindowKind::Main)
        .flat_map(|w| &w.tab_ids)
        .filter_map(|id| state.tabs.get(id))
        .filter(|tab| {
            &tab.profile_id == profile && AppCoordinator::private_tab_locked_in(state, &tab.id)
        })
        .filter_map(|tab| Url::parse(&tab.url).ok())
        .map(|url| url.origin().ascii_serialization())
        .collect()
}

impl Saved {
    fn into_item(self) -> SpatialItem {
        let site = label(&self.site);
        match self.reference {
            Reference::Note(id) => SpatialItem {
                kind: SpatialKind::Note,
                title: label(&self.title),
                detail: site,
                action: format!("note:edit:{id}"),
            },
            Reference::Snapshot(id) => SpatialItem {
                kind: SpatialKind::Document,
                title: title(&self.title, &site),
                detail: format!("{} · {site}", t("Offline snapshot")),
                action: format!("snapshot:read:{id}:0"),
            },
        }
    }
}

fn is_document(url: &Url) -> bool {
    if url.host_str() == Some("docs.google.com")
        && matches!(
            url.path_segments().and_then(|mut parts| parts.next()),
            Some("document" | "spreadsheets" | "presentation" | "forms" | "drawings")
        )
    {
        return true;
    }
    let Some((_, ext)) = url.path().rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "pdf"
            | "epub"
            | "doc"
            | "docx"
            | "odt"
            | "rtf"
            | "txt"
            | "md"
            | "ppt"
            | "pptx"
            | "odp"
            | "xls"
            | "xlsx"
            | "ods"
            | "csv"
    )
}

fn token(tab: &Tab) -> String {
    let mut digest = Sha256::new();
    for field in [
        tab.profile_id.as_str(),
        tab.window_id.as_str(),
        tab.id.as_str(),
        &tab.url,
    ] {
        digest.update((field.len() as u64).to_le_bytes());
        digest.update(field.as_bytes());
    }
    digest.update(tab.profile_generation.to_le_bytes());
    digest.update(tab.created_at.to_le_bytes());
    digest.update(tab.page.nav_seq.to_le_bytes());
    format!("tab:{:x}", digest.finalize())
}

fn describe(tab: &Tab) -> Option<SpatialItem> {
    let (kind, name, detail) = if tab.shows_new_tab() {
        (SpatialKind::Tab, t("New Tab").to_owned(), String::new())
    } else {
        if tab.url.len() > 8192 {
            return None;
        }
        let url = Url::parse(&tab.url).ok()?;
        let document = is_document(&url);
        if url.scheme() == "file" && document && url.host().is_none() {
            let path = url.to_file_path().ok()?;
            (
                SpatialKind::Document,
                label(&path.file_name()?.to_string_lossy()),
                t("File").to_owned(),
            )
        } else {
            if !safe_url(&tab.url) {
                return None;
            }
            let host = url.host_str()?;
            let kind = if document {
                SpatialKind::Document
            } else {
                SpatialKind::Tab
            };
            (kind, title(&tab.own_title(), host), label(host))
        }
    };
    Some(SpatialItem {
        kind,
        title: name,
        detail,
        action: token(tab),
    })
}

fn accessible(state: &BrowserState, id: &TabId) -> bool {
    !AppCoordinator::private_tab_locked_in(state, id)
        && state.split_of(id.as_str()).is_none_or(|split| {
            split
                .tab_ids()
                .iter()
                .all(|other| !AppCoordinator::private_tab_locked_in(state, other))
        })
}

fn tabs<'a>(state: &'a BrowserState, profile: &'a ProfileId) -> impl Iterator<Item = &'a Tab> {
    state
        .saved_windows()
        .filter(move |w| {
            w.kind == WindowKind::Main
                && w.profile_id == *profile
                && w.active_tab().is_none_or(|id| accessible(state, id))
                && state
                    .shown_peek(w.id.as_str())
                    .is_none_or(|peek| accessible(state, &peek.tab_id))
        })
        .flat_map(move |w| {
            w.tab_ids.iter().filter_map(move |id| {
                let tab = state.tabs.get(id)?;
                (tab.window_id == w.id
                    && tab.profile_id == *profile
                    && !tab.is_incognito()
                    && !tab.live.peek
                    && tab.live.account.is_none()
                    && tab.url.len() <= 8192
                    && tab.live.security != SecurityState::Dangerous
                    && accessible(state, id)
                    && yukon_state::pin_share::holder_of(state, id).is_none_or(|holder| {
                        holder.profile_id == *profile && accessible(state, &holder.id)
                    }))
                .then_some(tab.as_ref())
            })
        })
}

fn target<'a>(state: &'a BrowserState, request: &'a Request) -> Option<&'a Tab> {
    let origin = &request.origin;
    if !valid(state, origin)
        || state.tabs[&origin.tab].page.nav_seq != request.navigation
        || !accessible(state, &origin.tab)
    {
        return None;
    }
    tabs(state, &origin.profile).find(|tab| token(tab) == request.action && describe(tab).is_some())
}

fn activate(app: &AppCoordinator, request: &Request) -> Option<()> {
    let state = app.shown_state();
    let front = |view: &BrowserState| view.focus_order.first() == Some(&request.origin.window);
    if !front(&state) {
        return None;
    }
    let tab = target(&state, request)?;
    let id = &tab.id;
    let owner = &tab.window_id;
    if app.private_lock(owner).is_some() {
        return None;
    }
    app.dispatch_quietly_if(Action::ActivateTab { tab: id.clone() }, |state| {
        request.generation == app.fieldkit.generation()
            && !app.curtain_active()
            && front(state)
            && target(state, request).is_some_and(|item| item.id == *id)
    })?;
    if *owner != request.origin.window {
        app.dispatch_quietly_if(
            Action::FocusWindow {
                window: owner.clone(),
            },
            |state| {
                request.generation == app.fieldkit.generation()
                    && !app.curtain_active()
                    && front(state)
                    && valid(state, &request.origin)
                    && state.active_tab(owner.as_str()).is_some_and(|current| {
                        current.profile_id == request.origin.profile
                            && &current.id == id
                            && accessible(state, id)
                    })
            },
        )?;
        app.effect(ShellEffect::FocusWindow {
            window: owner.clone(),
        });
    }
    app.mark_dirty();
    Some(())
}

fn retry(message: &str) -> Panel {
    let mut panel = Panel::new(message);
    panel.rows.push(Row::new("", "").button(t("Refresh"), ""));
    panel
}

fn panel(state: &BrowserState, profile: &ProfileId, library: Library) -> Panel {
    if profile.is_incognito()
        || !state.profiles.contains_key(profile)
        || AppCoordinator::private_workspace_locked_in(state, profile)
    {
        return Panel::default();
    }
    let mut spatial = tabs(state, profile)
        .filter_map(describe)
        .collect::<Vec<_>>();
    let blocked = blocked_sites(state, profile);
    spatial.extend(
        library
            .items
            .into_iter()
            .filter(|item| !blocked.contains(&item.site))
            .map(Saved::into_item),
    );
    let message = if library.partial {
        t("Some saved items could not be loaded.")
    } else if spatial.is_empty() {
        t("No tabs, documents or notes to show yet.")
    } else {
        ""
    };
    if spatial.is_empty() {
        return retry(message);
    }
    Panel {
        spatial,
        ..Panel::new(message)
    }
}

pub(super) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    let old = || Panel::new(t("Reopen this tool from the compass."));
    if !app.accepts_tool(request) {
        return old();
    }
    if !request.action.is_empty() {
        return if activate(app, request).is_some() {
            Panel {
                dismiss: true,
                ..Panel::default()
            }
        } else {
            retry(t("The selected tab changed. Refresh the map."))
        };
    }
    let state = app.shown_state();
    let profile = &request.origin.profile;
    let Some(created) = state.profiles.get(profile).map(|p| p.created_at) else {
        return old();
    };
    let library = if let Some(root) = app.config.data_dir.clone() {
        let owner = profile.clone();
        crate::counted::prepare_in_background(app.background_executor.get(), "spatial", move || {
            Library::read(&root, &state, &owner)
        })
        .await
        .unwrap_or_else(|_| Library {
            partial: true,
            ..Library::default()
        })
    } else {
        Library::default()
    };
    let current = app.shown_state();
    if !app.accepts_tool(request)
        || current
            .profiles
            .get(profile)
            .is_none_or(|p| p.created_at != created)
    {
        return old();
    }
    panel(&current, profile, library)
}
