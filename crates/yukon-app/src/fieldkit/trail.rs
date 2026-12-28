use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::AppCoordinator;
use std::collections::{BTreeMap, HashMap};
use yukon_state::omnibox::url::host_of;
use yukon_state::tabs::{Tab, single_line};
use yukon_state::{Action, BrowserState, NewTab, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

const MAX_VISITS: usize = 256;
const MAX_TABS: usize = MAX_VISITS * 2;

#[derive(Default)]
pub(super) struct State {
    next: u64,
    observed: Option<i64>,
    visits: BTreeMap<u64, Visit>,
    tabs: HashMap<TabId, Cursor>,
}

struct Cursor {
    profile: ProfileId,
    tip: Option<u64>,
    since: i64,
}

struct Visit {
    profile: ProfileId,
    tab: TabId,
    parent: Option<u64>,
    at: i64,
    url: String,
    title: String,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.tabs.retain(|_, c| !remove(&c.profile));
    state.visits.retain(|_, v| !remove(&v.profile));
    if state.tabs.is_empty() {
        state.observed = None;
    }
}

pub(super) fn observe_trail(state: &mut State, browser: &BrowserState, now_ms: i64) {
    state.tabs.retain(|id, cursor| {
        browser
            .tabs
            .get(id)
            .is_some_and(|tab| tab.profile_id == cursor.profile)
    });
    state
        .visits
        .retain(|_, visit| browser.profiles.contains_key(&visit.profile));
    for tab in browser.tabs.values() {
        if tab.is_incognito() || tab.live.peek || !browser.profiles.contains_key(&tab.profile_id) {
            continue;
        }
        if !state.tabs.contains_key(&tab.id) {
            if state.tabs.len() == MAX_TABS || !tab.page.has_page() && tab.link_opener_id.is_none()
            {
                continue;
            }
            let tip = state.opener(browser, tab);
            state.tabs.insert(
                tab.id.clone(),
                Cursor {
                    profile: tab.profile_id.clone(),
                    tip,
                    since: state.observed.unwrap_or(now_ms).max(tab.created_at),
                },
            );
        }
        if !tab.page.has_page()
            || tab.live.navigation.is_some()
            || tab.live.loading
            || tab.live.discarded
        {
            continue;
        }
        state.record(browser, tab);
    }
    state.observed = Some(now_ms);
}

impl State {
    fn opener(&self, browser: &BrowserState, tab: &Tab) -> Option<u64> {
        if tab.restored_at.is_some() || tab.created_at < self.observed? {
            return None;
        }
        let opener = tab.link_opener_id.as_ref()?;
        let source = browser.tabs.get(opener)?;
        let id = self.tabs.get(opener)?.tip?;
        let visit = self.visits.get(&id)?;
        (visit.tab == *opener
            && visit.profile == tab.profile_id
            && source.url == visit.url
            && source.live.navigation.is_none()
            && visit.at <= tab.created_at)
            .then_some(id)
    }

    fn record(&mut self, browser: &BrowserState, tab: &Tab) {
        let Some(cursor) = self.tabs.get_mut(&tab.id) else {
            return;
        };
        if let Some(visit) = cursor.tip.and_then(|id| self.visits.get_mut(&id))
            && visit.tab == tab.id
            && visit.url == tab.url
        {
            if !tab.title.is_empty() && tab.title != visit.title {
                visit.title = label(&tab.title);
            }
            return;
        }
        if !safe_url(&tab.url) {
            if !tab.url.is_empty() && tab.url != "about:blank"
                || cursor
                    .tip
                    .and_then(|id| self.visits.get(&id))
                    .is_some_and(|v| v.tab == tab.id)
            {
                cursor.tip = None;
                cursor.since = cursor.since.max(self.observed.unwrap_or_default());
            }
            return;
        }
        let Some(entry) = browser
            .history_of(&tab.profile_id)
            .and_then(|history| history.get(&tab.url))
            .filter(|entry| entry.url == tab.url && entry.last_visit >= cursor.since)
        else {
            return;
        };
        self.next += 1;
        self.visits.insert(
            self.next,
            Visit {
                profile: tab.profile_id.clone(),
                tab: tab.id.clone(),
                parent: cursor.tip.filter(|id| self.visits.contains_key(id)),
                at: entry.last_visit,
                url: tab.url.clone(),
                title: label(&entry.title),
            },
        );
        cursor.tip = Some(self.next);
        cursor.since = entry.last_visit;
        if self.visits.len() > MAX_VISITS
            && let Some((id, gone)) = self.visits.pop_first()
            && let Some(stale) = self.tabs.get_mut(&gone.tab)
            && stale.tip == Some(id)
        {
            stale.tip = None;
            stale.since = gone.at.saturating_add(1);
        }
    }

    fn visit(&self, profile: &ProfileId, id: u64) -> Option<&Visit> {
        self.visits
            .get(&id)
            .filter(|v| v.profile == *profile && !profile.is_incognito())
    }

    fn panel(&self, profile: &ProfileId, target: Option<u64>) -> Panel {
        let mut rows = Vec::new();
        if let Some(mut id) = target {
            while let Some(visit) = self.visit(profile, id) {
                rows.push((id, visit));
                let Some(parent) = visit.parent else { break };
                id = parent;
            }
            if rows.is_empty() {
                return unavailable();
            }
            let mut panel = Panel::new(t("Path to this page"));
            for (depth, (id, visit)) in rows.into_iter().rev().enumerate() {
                let mut row = self.row(id, visit, depth, true);
                if depth == 0 {
                    row = row.button(t("All branches"), "");
                }
                panel.rows.push(row);
            }
            return panel;
        }
        let mut children = HashMap::<_, Vec<_>>::new();
        for (&id, visit) in &self.visits {
            if visit.profile != *profile || profile.is_incognito() {
                continue;
            }
            if let Some(parent) = visit.parent.filter(|p| self.visit(profile, *p).is_some()) {
                children.entry(parent).or_default().push((id, visit));
            } else {
                rows.push((id, visit));
            }
        }
        if rows.is_empty() {
            return Panel::new(t(
                "Browse a few pages to start a trail. Private tabs stay out of the tree.",
            ));
        }
        let mut panel = Panel::new(t(
            "This session’s pages branch when you open a link in another tab.",
        ));
        let mut stack: Vec<_> = rows.into_iter().map(|node| (node, 0, true)).collect();
        while let Some(((id, visit), depth, last)) = stack.pop() {
            let mut row = self.row(id, visit, depth, last);
            if depth > 0 {
                row = row.button(t("Show path"), format!("path:{id}"));
            }
            panel.rows.push(row);
            if let Some(branch) = children.remove(&id) {
                for (index, node) in branch.into_iter().enumerate() {
                    stack.push((node, depth + 1, index == 0));
                }
            }
        }
        panel
    }

    fn row(&self, id: u64, visit: &Visit, depth: usize, last: bool) -> Row {
        let title = if visit.title.is_empty() {
            host_of(&visit.url)
        } else {
            visit.title.clone()
        };
        let title = match (depth, last) {
            (0, _) => title,
            (_, true) => format!("└─ {title}"),
            (_, false) => format!("├─ {title}"),
        };
        let address = match visit.url.char_indices().nth(200) {
            Some((end, _)) => format!("{}…", &visit.url[..end]),
            None => visit.url.clone(),
        };
        let detail = if let Some(parent) = visit.parent.and_then(|p| self.visit(&visit.profile, p))
        {
            let how = if visit.tab == parent.tab {
                t("In the same tab")
            } else {
                t("In a new tab")
            };
            format!("{how} · {} → {address}", host_of(&parent.url))
        } else {
            address
        };
        Row::new(title, detail)
            .depth(depth)
            .button(t("Open in New Tab"), format!("open:{id}"))
    }
}

fn label(title: &str) -> String {
    let cut = title.char_indices().nth(120);
    single_line(cut.map_or(title, |(i, _)| &title[..i]))
}

fn unavailable() -> Panel {
    Panel::new(t("This page is no longer in the trail."))
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let trail = &app.fieldkit.trail;
    if action.is_empty() {
        return trail.lock().panel(profile, None);
    }
    let (verb, id) = action.split_once(':').unwrap_or_default();
    let Ok(id) = id.parse::<u64>() else {
        return unavailable();
    };
    if verb == "path" {
        return trail.lock().panel(profile, Some(id));
    }
    let Some(url) = trail.lock().visit(profile, id).map(|page| page.url.clone()) else {
        return unavailable();
    };
    if verb != "open" || !safe_url(&url) {
        return unavailable();
    }
    if app
        .dispatch_action(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url),
                require_profile: Some(profile.clone()),
                ..NewTab::default()
            },
        })
        .is_err()
    {
        return Panel::new(t("Could not open this page."));
    }
    trail.lock().panel(profile, None)
}

#[cfg(test)]
mod tests;
