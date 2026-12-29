use std::collections::HashMap;
use yukon_state::groups::ancestors;
use yukon_state::saved_layout::{
    LayoutGroup, LayoutSlot, LayoutSplit, LayoutTab, MAX_LAYOUT_GROUPS, MAX_LAYOUT_TABS,
    SavedLayout,
};
use yukon_state::splits::SplitSlot;
use yukon_state::tabs::SecurityState;
use yukon_state::windows::BrowserWindow;
use yukon_state::{BrowserState, GroupId, TabId};

use super::super::safe_url;

pub(in crate::fieldkit) fn eligible(raw: &str) -> bool {
    if !safe_url(raw) || raw.contains('#') {
        return false;
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    let sensitive = |part: &str| {
        let part = part.to_ascii_lowercase();
        matches!(
            part.as_str(),
            "code" | "key" | "sig" | "auth" | "otp" | "state" | "sso" | "jwt" | "login" | "logout"
        ) || [
            "password",
            "passwd",
            "token",
            "secret",
            "signature",
            "credential",
            "session",
            "oauth",
            "api_key",
            "apikey",
            "magic-link",
        ]
        .iter()
        .any(|key| part.contains(key))
    };
    !url.query_pairs().any(|(key, _)| sensitive(&key))
        && !url.path_segments().into_iter().flatten().any(sensitive)
}

fn group_index(
    browser: &BrowserState,
    window: &BrowserWindow,
    id: &TabId,
    groups: &mut Vec<LayoutGroup>,
    indices: &mut HashMap<GroupId, usize>,
) -> Option<usize> {
    let inner = browser.group_of(id.as_str())?;
    if let Some(index) = indices.get(&inner.id) {
        return Some(*index);
    }
    let mut parent = None;
    for gid in ancestors(&browser.groups, inner.id.as_str())
        .into_iter()
        .rev()
        .chain([inner.id.clone()])
    {
        let group = browser.groups.get(&gid)?;
        if group.profile_id != window.profile_id || group.window_id != window.id {
            return None;
        }
        if let Some(index) = indices.get(&gid) {
            parent = Some(*index);
            continue;
        }
        if groups.len() == MAX_LAYOUT_GROUPS {
            return None;
        }
        indices.insert(gid, groups.len());
        groups.push(LayoutGroup {
            name: group.name.chars().take(128).collect(),
            collapsed: group.collapsed,
            color: group.color,
            parent,
            ..LayoutGroup::default()
        });
        parent = Some(groups.len() - 1);
    }
    parent
}

fn slot(slot: &SplitSlot, indices: &HashMap<&TabId, usize>) -> Option<LayoutSlot> {
    Some(match slot {
        SplitSlot::Pane { size, tab_id } => LayoutSlot::Pane {
            size: *size,
            tab: *indices.get(tab_id)?,
        },
        SplitSlot::Stack {
            size,
            stack,
            stack_sizes,
        } => LayoutSlot::Stack {
            size: *size,
            stack: [*indices.get(&stack[0])?, *indices.get(&stack[1])?],
            stack_sizes: *stack_sizes,
        },
    })
}

pub(super) fn layout(
    browser: &BrowserState,
    window: &BrowserWindow,
    previous: Option<&SavedLayout>,
) -> Option<SavedLayout> {
    let history = browser.history_of(&window.profile_id)?;
    collect(browser, window, previous, |url| history.get(url).is_some())
}

pub(in crate::fieldkit) fn workbench_layout(
    browser: &BrowserState,
    window: &BrowserWindow,
) -> Option<SavedLayout> {
    let mut layout = collect(browser, window, None, |_| true)?;
    let active = window.active_tab_ids.get(&window.profile_id);
    let mut selected = None;
    let mut recent = None;
    for (i, tab) in layout.tabs.iter_mut().enumerate() {
        let listed = browser.tabs.get(tab.id.as_ref()?)?;
        if Some(&listed.id) == active {
            selected = Some(i);
        }
        if recent.is_none_or(|(time, _)| listed.last_active_at > time) {
            recent = Some((listed.last_active_at, i));
        }
        tab.title = listed
            .title
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        tab.custom_title = listed
            .custom_title
            .as_deref()
            .map(|s| {
                s.chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty());
    }
    layout.active = selected.or_else(|| recent.map(|(_, i)| i));
    Some(layout)
}

fn collect(
    browser: &BrowserState,
    window: &BrowserWindow,
    previous: Option<&SavedLayout>,
    keep: impl Fn(&str) -> bool,
) -> Option<SavedLayout> {
    let profile = &window.profile_id;
    let mut layout = SavedLayout {
        window: Some(window.id.clone()),
        profile: Some(profile.clone()),
        ..SavedLayout::default()
    };
    let mut groups = HashMap::new();
    let mut indices = HashMap::new();
    for id in &window.tab_ids {
        let Some(tab) = browser.tabs.get(id) else {
            continue;
        };
        if tab.is_incognito()
            || &tab.profile_id != profile
            || tab.window_id != window.id
            || tab.live.peek
            || tab.live.security == SecurityState::Dangerous
            || tab.url.len() > 8192
            || !keep(&tab.url)
            || (previous
                .and_then(|layout| layout.tabs.get(indices.len()))
                .is_none_or(|captured| captured.url != tab.url)
                && !eligible(&tab.url))
        {
            continue;
        }
        if layout.tabs.len() == MAX_LAYOUT_TABS {
            return None;
        }
        indices.insert(id, layout.tabs.len());
        layout.tabs.push(LayoutTab {
            id: Some(id.clone()),
            url: tab.url.clone(),
            container: tab.container_id.clone(),
            muted: tab.muted,
            group: group_index(browser, window, id, &mut layout.groups, &mut groups),
            ..LayoutTab::default()
        });
    }
    if layout.tabs.is_empty() {
        return None;
    }
    let last_active = previous.and_then(|layout| layout.tabs.get(layout.active?)?.id.as_ref());
    layout.active = window
        .active_tab_ids
        .get(profile)
        .and_then(|tab| indices.get(tab))
        .or_else(|| last_active.and_then(|tab| indices.get(tab)))
        .copied()
        .or(Some(0));
    layout.splits = browser
        .splits
        .values()
        .filter(|split| split.window_id == window.id)
        .filter_map(|split| {
            Some(LayoutSplit {
                id: None,
                orientation: split.orientation,
                slots: split
                    .slots
                    .iter()
                    .map(|s| slot(s, &indices))
                    .collect::<Option<Vec<_>>>()?,
            })
        })
        .collect();
    Some(layout)
}
