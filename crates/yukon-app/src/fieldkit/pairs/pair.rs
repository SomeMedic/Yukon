use serde::{Deserialize, Serialize};
use std::collections::{HashSet, hash_map::RandomState};
use std::hash::BuildHasher;
use url::Url;
use yukon_state::model::Orientation;
use yukon_state::splits::SplitSlot;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::{BrowserState, ContainerId, ProfileId, TabId, WindowId};

use super::{AppCoordinator, Origin, timeline};

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Page {
    pub url: String,
    pub container: Option<ContainerId>,
}

impl Page {
    pub fn from_tab(tab: &Tab) -> Option<Self> {
        if tab.url.len() > 8192 || !tab.url.starts_with("http") {
            return None;
        }
        Some(Self {
            url: Url::parse(&tab.url).ok()?.to_string(),
            container: tab.container_id.clone(),
        })
    }

    pub fn host(&self) -> String {
        Url::parse(&self.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default()
    }

    fn valid(&self) -> bool {
        timeline::eligible(&self.url)
            && Url::parse(&self.url).is_ok_and(|u| u.as_str() == self.url)
            && self.container.as_ref().is_none_or(ContainerId::is_usable)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pair {
    pub name: String,
    pub pages: [Page; 2],
    pub sizes: [f64; 2],
    pub orientation: Orientation,
}

pub(super) fn usable(state: &BrowserState, tab: &Tab, profile: &ProfileId) -> bool {
    tab.profile_id == *profile
        && !tab.is_incognito()
        && !tab.live.peek
        && tab.live.navigation.is_none()
        && tab.live.account.is_none()
        && !matches!(
            tab.live.security,
            SecurityState::Dangerous | SecurityState::Internal
        )
        && !AppCoordinator::private_tab_locked_in(state, &tab.id)
        && yukon_state::pin_share::holder_of(state, &tab.id).is_none_or(|holder| {
            holder.profile_id == *profile
                && !AppCoordinator::private_tab_locked_in(state, &holder.id)
        })
}

pub(super) fn locked_sites(state: &BrowserState, profile: &ProfileId) -> HashSet<String> {
    state
        .saved_windows()
        .flat_map(|window| &window.tab_ids)
        .filter_map(|id| state.tabs.get(id))
        .filter(|tab| {
            &tab.profile_id == profile && AppCoordinator::private_tab_locked_in(state, &tab.id)
        })
        .filter_map(|tab| Url::parse(&tab.url).ok())
        .map(|url| url.origin().ascii_serialization())
        .collect()
}

pub(super) fn available(state: &BrowserState, window: &WindowId, profile: &ProfileId) -> bool {
    state.windows.get(window).is_some_and(|w| {
        w.kind == yukon_state::windows::WindowKind::Main
            && w.profile_id == *profile
            && w.active_tab().is_none_or(|id| {
                !AppCoordinator::private_tab_locked_in(state, id)
                    && state.split_of(id.as_str()).is_none_or(|split| {
                        split
                            .tab_ids()
                            .iter()
                            .all(|other| !AppCoordinator::private_tab_locked_in(state, other))
                    })
            })
            && state
                .shown_peek(window.as_str())
                .is_none_or(|peek| !AppCoordinator::private_tab_locked_in(state, &peek.tab_id))
    })
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 80
        && !name.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

impl Pair {
    pub fn valid(&self) -> bool {
        valid_name(&self.name)
            && self.pages[0] != self.pages[1]
            && self.pages.iter().all(Page::valid)
            && self.sizes.iter().all(|s| *s > 0.0 && *s < 1.0)
            && (self.sizes[0] + self.sizes[1] - 1.0).abs() < 1e-6
    }

    pub fn same_pages(&self, other: &Self) -> bool {
        self.pages == other.pages
            || self.pages[0] == other.pages[1] && self.pages[1] == other.pages[0]
    }

    pub fn key(&self, salt: &RandomState, owner: &str) -> u64 {
        salt.hash_one((
            owner,
            &self.pages,
            &self.name,
            self.orientation,
            self.sizes.map(f64::to_bits),
        ))
    }

    pub fn blocked(&self, sites: &HashSet<String>) -> bool {
        !sites.is_empty()
            && self.pages.iter().any(|page| {
                Url::parse(&page.url)
                    .is_ok_and(|url| sites.contains(&url.origin().ascii_serialization()))
            })
    }

    pub fn label(&self) -> String {
        let arrow = match self.orientation {
            Orientation::Horizontal => " → ",
            Orientation::Vertical => " ↓ ",
        };
        format!("{}{}{}", self.pages[0].host(), arrow, self.pages[1].host())
    }
}

pub(super) fn candidates(
    state: &BrowserState,
    origin: &Origin,
    salt: &RandomState,
    owner: &str,
) -> Vec<(u64, Pair)> {
    let Some(window) = state.windows.get(&origin.window) else {
        return Vec::new();
    };
    if !available(state, &origin.window, &origin.profile) {
        return Vec::new();
    }
    let mut list = Vec::new();
    let blocked = locked_sites(state, &origin.profile);
    for id in &window.tab_ids {
        let Some(split) = state.split_of(id.as_str()) else {
            continue;
        };
        let [
            SplitSlot::Pane {
                size: a,
                tab_id: first,
            },
            SplitSlot::Pane {
                size: b,
                tab_id: second,
            },
        ] = split.slots.as_slice()
        else {
            continue;
        };
        if id != first || split.window_id != window.id {
            continue;
        }
        let source = |id: &TabId| {
            let tab = state.tabs.get(id)?;
            (tab.window_id == window.id
                && usable(state, tab, &origin.profile)
                && timeline::eligible(&tab.url))
            .then_some(tab)
        };
        let (Some(left), Some(right)) = (source(first), source(second)) else {
            continue;
        };
        let (Some(p), Some(q)) = (Page::from_tab(left), Page::from_tab(right)) else {
            continue;
        };
        let mut pair = Pair {
            name: String::new(),
            pages: [p, q],
            orientation: split.orientation,
            sizes: [*a, *b],
        };
        pair.name = pair
            .label()
            .chars()
            .take(80)
            .collect::<String>()
            .trim()
            .to_owned();
        if !pair.valid() || pair.blocked(&blocked) {
            continue;
        }
        let stamp = |tab: &Tab| {
            (
                tab.id.clone(),
                tab.created_at,
                tab.page.nav_seq,
                tab.profile_generation,
            )
        };
        let token = salt.hash_one((
            pair.key(salt, owner),
            &split.id,
            &window.id,
            stamp(left),
            stamp(right),
        ));
        list.push((token, pair));
    }
    list
}
