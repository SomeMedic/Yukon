use super::{AppCoordinator, BrowserState, Origin, ProfileId, digest, safe_url, spatial, timeline};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use url::Url;
use yukon_state::TabId;
use yukon_state::tabs::{SecurityState, Tab};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Entry {
    Page { url: String, title: String },
    Note { site: String, text: String },
}

#[derive(Clone)]
pub(super) struct Pick {
    pub item: Entry,
    pub source: Option<String>,
}

pub(super) struct Choices {
    pub available: Vec<Pick>,
    pub selected: Vec<Pick>,
    pub blocked: HashSet<String>,
}

fn unsafe_char(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

pub(super) fn label(raw: &str, max: usize) -> String {
    raw.chars()
        .filter(|&c| !unsafe_char(c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn address(raw: &str) -> Option<Url> {
    if !safe_url(raw) || raw.chars().any(unsafe_char) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let (page, anchor) = url.as_str().split_once('#').unwrap_or((url.as_str(), ""));
    if url.as_str().len() > 8192
        || !timeline::eligible(page)
        || anchor.contains(['=', '?', '&', '#'])
        || !anchor.is_empty()
            && !timeline::eligible(&format!("{}/{anchor}", url.origin().ascii_serialization()))
    {
        return None;
    }
    Some(url)
}

impl Entry {
    pub fn valid(&self) -> bool {
        match self {
            Self::Page { url, title } => {
                !title.is_empty()
                    && label(title, 160) == *title
                    && address(url).is_some_and(|parsed| parsed.as_str() == url)
            }
            Self::Note { site, text } => {
                safe_url(site)
                    && Url::parse(site).is_ok_and(|url| url.origin().ascii_serialization() == *site)
                    && !text.trim().is_empty()
                    && text.len() <= 8192
                    && !text
                        .chars()
                        .any(|c| unsafe_char(c) || c.is_control() && c != '\n' && c != '\t')
            }
        }
    }

    pub fn site(&self) -> String {
        match self {
            Self::Page { url, .. } => Url::parse(url)
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_default(),
            Self::Note { site, .. } => site.clone(),
        }
    }

    pub fn key(&self) -> String {
        match self {
            Self::Page { url, .. } => url.clone(),
            Self::Note { site, text } => format!("{site}\n{text}"),
        }
    }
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

fn ordinary(tab: &Tab, profile: &ProfileId) -> bool {
    tab.profile_id == *profile
        && !tab.is_incognito()
        && !tab.live.peek
        && tab.live.account.is_none()
        && tab.live.navigation.is_none()
        && tab.live.security != SecurityState::Dangerous
}

fn page(state: &BrowserState, origin: &Origin, tab: &Tab) -> Option<Pick> {
    if tab.window_id != origin.window
        || !ordinary(tab, &origin.profile)
        || !accessible(state, &tab.id)
        || yukon_state::pin_share::holder_of(state, &tab.id).is_some_and(|holder| {
            !ordinary(holder, &origin.profile) || !accessible(state, &holder.id)
        })
    {
        return None;
    }
    let url = address(&tab.url)?;
    let title = label(&tab.display_title(), 160);
    let title = if title.is_empty() || title.contains("://") || title.contains(['?', '#']) {
        label(url.host_str()?, 160)
    } else {
        title
    };
    let key = digest(&format!(
        "{}:{}:{}:{}:{}:{}",
        tab.id, tab.created_at, tab.profile_generation, tab.page.nav_seq, url, title
    ));
    Some(Pick {
        item: Entry::Page {
            url: url.into(),
            title,
        },
        source: Some(key),
    })
}

impl Choices {
    pub fn gather(
        state: &BrowserState,
        origin: &Origin,
        notes: Vec<spatial::Saved>,
    ) -> Option<Self> {
        if origin.profile.is_incognito()
            || !super::super::valid(state, origin)
            || AppCoordinator::private_workspace_locked_in(state, &origin.profile)
            || !accessible(state, &origin.tab)
        {
            return None;
        }
        let window = state
            .saved_windows()
            .find(|window| window.id == origin.window)?;
        let blocked = state
            .saved_windows()
            .flat_map(|window| &window.tab_ids)
            .filter_map(|id| state.tabs.get(id))
            .filter(|tab| tab.profile_id == origin.profile && !accessible(state, &tab.id))
            .filter_map(|tab| Url::parse(&tab.url).ok())
            .map(|url| url.origin().ascii_serialization())
            .collect::<HashSet<_>>();
        let mut selected = Vec::new();
        let selection = &window.chrome.selection;
        let mut pages = window
            .tab_ids
            .iter()
            .filter_map(|id| {
                let item = page(state, origin, state.tabs.get(id)?)?;
                let active = if selection.is_empty() {
                    *id == origin.tab
                } else {
                    selection.contains(id)
                };
                Some((active, item))
            })
            .collect::<Vec<_>>();
        pages.sort_by_key(|(active, _)| !active);
        let mut available = Vec::new();
        let mut seen = HashSet::new();
        for (active, pick) in pages {
            if !blocked.contains(&pick.item.site()) && seen.insert(pick.item.key()) {
                if active {
                    selected.push(pick.clone());
                }
                available.push(pick);
            }
        }
        for note in notes {
            let spatial::Reference::Note(id) = note.reference else {
                continue;
            };
            let item = Entry::Note {
                site: note.site,
                text: note.title,
            };
            if item.valid() && !blocked.contains(&item.site()) && seen.insert(item.key()) {
                available.push(Pick {
                    item,
                    source: Some(id.to_string()),
                });
            }
        }
        Some(Self {
            available,
            selected,
            blocked,
        })
    }

    pub fn current(&self, pick: &Pick) -> bool {
        !self.blocked.contains(&pick.item.site())
            && (pick.source.is_none()
                || self
                    .available
                    .iter()
                    .any(|now| now.source == pick.source && now.item == pick.item))
    }
}
