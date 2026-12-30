use std::collections::{HashSet, hash_map::RandomState};
use std::hash::BuildHasher;

use uuid::Uuid;
use yukon_state::tabs::Tab;
use yukon_state::{BrowserState, TabId};
use yukon_ui::i18n::t;

use super::address::{Address, label_ok};
use super::archive::Book;
use super::ports::Listener;
use super::{Origin, Panel, Row};

const PAGE_SIZE: usize = 6;
const MAX_TABS: usize = 256;

#[derive(Clone, Debug)]
pub(super) struct Source {
    pub(super) address: Address,
    pub(super) tab: TabId,
    name: String,
    pub(super) version: u64,
}

pub(super) fn source(tab: &Tab, origin: &Origin, key: &RandomState) -> Option<Source> {
    if tab.window_id != origin.window
        || tab.profile_id != origin.profile
        || tab.is_incognito()
        || tab.live.peek
        || tab.live.account.is_some()
        || tab.container_id.is_some()
        || !tab.page.has_page()
        || tab.url.len() > 8192
    {
        return None;
    }
    let address = Address::from_url(&tab.url)?;
    if !super::super::safe_url(&tab.url)
        || !super::super::timeline::eligible(tab.url.split('#').next()?)
    {
        return None;
    }
    let name = tab.title.trim();
    let name = if label_ok(name) && !tab.url.contains(['?', '#']) {
        name.to_owned()
    } else {
        String::new()
    };
    Some(Source {
        address,
        tab: tab.id.clone(),
        name,
        version: key.hash_one((&tab.id, tab.profile_generation, tab.page.nav_seq, &tab.url)),
    })
}

pub(super) fn sources(browser: &BrowserState, origin: &Origin, key: &RandomState) -> Vec<Source> {
    let mut tabs = browser.view_tabs(origin.window.as_str(), Some(&origin.profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let mut seen = HashSet::new();
    tabs.into_iter()
        .filter_map(|tab| source(tab, origin, key))
        .filter(|item| seen.insert(item.address.clone()))
        .take(MAX_TABS)
        .collect()
}

#[derive(Debug)]
pub(super) struct Project {
    pub(super) address: Address,
    pub(super) tab: Option<(TabId, u64)>,
    pub(super) revision: Option<Uuid>,
    pub(super) token: u64,
    name: String,
    server: Option<Listener>,
}

pub(super) fn list(
    book: &Book,
    sources: &[Source],
    ports: &[Listener],
    key: &RandomState,
    scope: u64,
) -> Vec<Project> {
    let mut projects = Vec::new();
    let mut seen = HashSet::new();
    let saved = book
        .saved
        .iter()
        .filter_map(|entry| Address::from_url(&entry.site));
    let tabs = sources.iter().map(|source| source.address.clone());
    let known: Vec<_> = saved.chain(tabs).collect();
    let detected = ports
        .iter()
        .copied()
        .filter(|server| server.dev_port() && !known.iter().any(|a| a.matches(server)))
        .filter_map(Address::listener);
    for address in known.iter().cloned().chain(detected) {
        if !seen.insert(address.clone()) {
            continue;
        }
        let source = sources.iter().find(|source| source.address == address);
        let saved = book.saved.iter().find(|saved| saved.site == address.site);
        let revision = saved.map(|entry| entry.revision);
        let server = ports.iter().find(|s| address.matches(s)).copied();
        let name = saved
            .map(|item| item.name.as_str())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                source
                    .map(|source| source.name.as_str())
                    .filter(|name| !name.is_empty())
            })
            .map(str::to_owned)
            .unwrap_or_else(|| {
                format!(
                    "{} · {}",
                    server.map_or("localhost", |s| s.runtime),
                    address.port
                )
            });
        let token = key.hash_one((scope, &address, revision, source.map(|s| s.version), server));
        projects.push(Project {
            address,
            tab: source.map(|s| (s.tab.clone(), s.version)),
            revision,
            token,
            name,
            server,
        });
    }
    projects
}

pub(super) fn panel(
    projects: &[Project],
    known: bool,
    writable: bool,
    message: &str,
    page: usize,
) -> Panel {
    let mut panel = Panel::new(message);
    let count = projects.len().div_ceil(PAGE_SIZE);
    let page = page.min(count.saturating_sub(1));
    let mut heading = Row::new(t("Local projects"), projects.len().to_string())
        .section()
        .button(t("Refresh"), "");
    if page > 0 {
        heading = heading.button(t("Previous"), format!("page:{}", page - 1));
    }
    if page + 1 < count {
        heading = heading.button(t("Next"), format!("page:{}", page + 1));
    }
    panel.rows.push(heading);
    if projects.is_empty() {
        panel.rows.push(Row::new(
            t("No local projects yet"),
            t("Try adding 3000 or https://localhost:8443 to get started."),
        ));
    }
    for project in projects.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
        let status = match project.server {
            Some(_) => t("Port open"),
            None if known => t("No matching server found"),
            None => t("Port status unknown"),
        };
        let mut detail = format!("{} · {status}", project.address.site);
        if let Some(server) = project.server
            && !project.name.starts_with(&format!("{} · ", server.runtime))
        {
            detail.push_str(" · ");
            detail.push_str(server.runtime);
        }
        let token = project.token;
        let label = if project.tab.is_some() {
            t("Go to tab")
        } else {
            t("Open")
        };
        let mut row = Row::new(&project.name, detail).button(label, format!("open:{token}"));
        if writable {
            row = if project.revision.is_some() {
                row.button(t("Remove"), format!("remove:{token}"))
            } else {
                row.button(t("Save"), format!("pin:{token}"))
            };
        }
        panel.rows.push(row);
    }
    panel
}
