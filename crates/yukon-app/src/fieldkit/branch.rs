mod close;
mod save;
#[cfg(test)]
mod tests;

use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::{AppCoordinator, ShellEffect};
use std::collections::{BTreeMap, HashMap, HashSet};
use yukon_state::tabs::{Tab, single_line};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BookmarkId, BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::{t, tf};

const LINK_LIMIT: usize = 512;

#[derive(Default)]
pub(super) struct State {
    serial: u64,
    branches: BTreeMap<u64, Branch>,
    known: HashSet<TabId>,
}

struct Branch {
    profile: ProfileId,
    original: TabId,
    title: String,
    members: BTreeMap<TabId, u64>,
    links: Vec<(String, String)>,
    truncated: bool,
    folder: Option<BookmarkId>,
}

fn ordinary(tab: &Tab, profile: &ProfileId) -> bool {
    &tab.profile_id == profile && !tab.is_incognito() && !tab.live.peek
}

fn title(tab: &Tab) -> String {
    single_line(&tab.display_title().chars().take(96).collect::<String>())
}

fn can_start(browser: &BrowserState, profile: &ProfileId, tab: &Tab) -> bool {
    ordinary(tab, profile)
        && browser
            .window(tab.window_id.as_str())
            .is_some_and(|window| window.kind == WindowKind::Main && window.profile_id == *profile)
        && safe_url(&tab.url)
        && tab.live.navigation.is_none()
}

impl Branch {
    fn record(&mut self, tab: &Tab) {
        if !ordinary(tab, &self.profile) || tab.live.navigation.is_some() || !safe_url(&tab.url) {
            return;
        }
        let Ok(url) = url::Url::parse(&tab.url) else {
            return;
        };
        if url.as_str().len() > 8192 {
            return;
        }
        if let Some((_, label)) = self.links.iter_mut().find(|(key, _)| key == url.as_str()) {
            if !tab.title.is_empty() && !tab.live.loading {
                *label = title(tab);
            }
        } else if self.links.len() == LINK_LIMIT {
            self.truncated = true;
        } else {
            let name = if tab.live.loading {
                address(url.as_str())
            } else {
                title(tab)
            };
            self.links.push((url.into(), name));
        }
    }

    fn summary(&self, id: u64) -> Row {
        let mut detail = tf(
            "Open tabs: {tabs} · Unique pages: {pages}",
            &[
                ("tabs", &self.members.len().to_string()),
                ("pages", &self.links.len().to_string()),
            ],
        );
        if self.truncated {
            detail.push(' ');
            detail.push_str(t("Only the first 512 unique web addresses are kept."));
        }
        Row::new(self.title.clone(), detail)
            .button(t("Save to bookmarks"), format!("save:{id}"))
            .button(
                if self.members.is_empty() {
                    t("Forget branch")
                } else {
                    t("Close branch")
                },
                format!("close:{id}"),
            )
    }

    fn review(&self, browser: &BrowserState, id: u64) -> Panel {
        let mut panel = Panel::new(t(
            "Separate a tab to keep it open when you close the branch.",
        ));
        panel
            .rows
            .push(self.summary(id).button(t("All branches"), ""));
        for tab in self.members.keys().filter_map(|key| browser.tabs.get(key)) {
            if ordinary(tab, &self.profile) {
                panel.rows.push(
                    Row::new(
                        if safe_url(&tab.url) {
                            title(tab)
                        } else {
                            t("Tab").to_owned()
                        },
                        address(&tab.url),
                    )
                    .button(t("Go to tab"), format!("go:{id}:{}", tab.id))
                    .button(t("Separate tab"), format!("keep:{id}:{}", tab.id)),
                );
            }
        }
        panel.rows.push(Row::new(
            t("Pages in this collection"),
            t("Includes earlier pages and closed branch tabs."),
        ));
        panel.rows.extend(
            self.links
                .iter()
                .map(|(url, title)| Row::new(title.clone(), address(url))),
        );
        panel
    }
}

fn address(url: &str) -> String {
    if !safe_url(url) {
        return String::new();
    }
    url.char_indices()
        .nth(160)
        .map_or_else(|| url.to_owned(), |(i, _)| format!("{}…", &url[..i]))
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.branches.retain(|_, branch| !remove(&branch.profile));
    if state.branches.is_empty() {
        state.known.clear();
    }
}

fn branch_tabs(browser: &BrowserState) -> impl Iterator<Item = &std::sync::Arc<Tab>> {
    browser
        .saved_windows()
        .filter(|window| window.kind == yukon_state::windows::WindowKind::Main)
        .flat_map(move |window| {
            window.tab_ids.iter().filter_map(move |key| {
                browser
                    .tabs
                    .get(key)
                    .filter(|tab| tab.window_id == window.id && tab.profile_id == window.profile_id)
            })
        })
}

pub(super) fn observe(state: &mut State, browser: &BrowserState) {
    clear(state, |profile| !browser.profiles.contains_key(profile));
    if state.branches.is_empty() {
        return;
    }
    let mut children = HashMap::<_, Vec<_>>::new();
    for tab in branch_tabs(browser) {
        if let Some(parent) = &tab.link_opener_id
            && !state.known.contains(&tab.id)
            && tab.restored_at.is_none()
            && !tab.live.peek
            && !tab.is_incognito()
        {
            children.entry(parent).or_default().push(tab);
        }
    }
    for branch in state.branches.values_mut() {
        branch.members.retain(|key, generation| {
            browser.tabs.get(key).is_none_or(|tab| {
                ordinary(tab, &branch.profile) && tab.profile_generation == *generation
            })
        });
        let mut pending: Vec<_> = branch.members.keys().cloned().collect();
        while let Some(parent) = pending.pop() {
            let Some(opened) = children.remove(&parent) else {
                continue;
            };
            for tab in opened {
                if tab.id != branch.original && ordinary(tab, &branch.profile) {
                    branch
                        .members
                        .insert(tab.id.clone(), tab.profile_generation);
                    pending.push(tab.id.clone());
                }
            }
        }
        branch
            .members
            .retain(|key, _| browser.tabs.contains_key(key));
        let pages: Vec<_> = branch
            .members
            .keys()
            .filter_map(|key| browser.tabs.get(key))
            .collect();
        for tab in pages {
            branch.record(tab);
        }
    }
    state.known = browser.tabs.keys().cloned().collect();
}

impl State {
    fn branch(&mut self, profile: &ProfileId, id: u64) -> Option<&mut Branch> {
        self.branches
            .get_mut(&id)
            .filter(|b| &b.profile == profile && !profile.is_incognito())
    }

    fn begin(&mut self, browser: &BrowserState, original: &Tab, copy: &Tab) -> Option<u64> {
        if original.id == copy.id
            || !ordinary(original, &original.profile_id)
            || !safe_url(&original.url)
            || original.live.navigation.is_some()
            || !ordinary(copy, &original.profile_id)
            || self
                .branches
                .values()
                .any(|branch| branch.members.contains_key(&copy.id))
        {
            return None;
        }
        let mut branch = Branch {
            profile: original.profile_id.clone(),
            original: original.id.clone(),
            title: title(original),
            members: BTreeMap::from([(copy.id.clone(), copy.profile_generation)]),
            links: Vec::new(),
            truncated: false,
            folder: None,
        };
        branch.record(original);
        self.serial += 1;
        self.branches.insert(self.serial, branch);
        self.known = browser.tabs.keys().cloned().collect();
        Some(self.serial)
    }

    fn overview(&self, browser: &BrowserState, profile: &ProfileId) -> Panel {
        let mut panel = Panel::new(t(
            "Start from a copy. The original stays open. Links opened from the copy join this temporary branch.",
        ));
        let mut members = HashSet::<&TabId>::new();
        for (&id, branch) in self
            .branches
            .iter()
            .rev()
            .filter(|(_, b)| &b.profile == profile)
        {
            members.extend(branch.members.keys());
            panel.rows.push(
                branch
                    .summary(id)
                    .button(t("Review branch"), format!("review:{id}")),
            );
        }
        for tab in branch_tabs(browser)
            .filter(|tab| !members.contains(&tab.id) && can_start(browser, profile, tab))
        {
            panel
                .rows
                .push(Row::new(title(tab), address(&tab.url)).button(
                    t("Start branch"),
                    format!("start:{}:{}", tab.page.nav_seq, tab.id),
                ));
        }
        if panel.rows.is_empty() {
            panel.message = t("Open a web page in this profile to start a branch.").to_owned();
        }
        panel
    }
}

fn focus(app: &AppCoordinator, from: &WindowId, target: &WindowId) {
    if from != target
        && app
            .dispatch_action(Action::FocusWindow {
                window: target.clone(),
            })
            .is_ok()
    {
        app.effect(ShellEffect::FocusWindow {
            window: target.clone(),
        });
    }
}

fn unavailable() -> Panel {
    Panel::new(t("This branch or tab changed. Reopen Branch to refresh."))
}

fn start(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    key: &str,
    seq: u64,
) -> Option<Panel> {
    let before = app.shown_state();
    let original = before.tab(key)?;
    if !can_start(&before, profile, original)
        || original.page.nav_seq != seq
        || app
            .fieldkit
            .branch
            .lock()
            .branches
            .values()
            .any(|b| b.members.contains_key(&original.id))
    {
        return None;
    }
    let copy = app
        .dispatch_action(Action::DuplicateTab {
            tab: original.id.clone(),
            background: false,
        })
        .ok()?
        .tab?;
    let browser = app.shown_state();
    let created = browser.tabs.get(&copy)?;
    if before.tabs.contains_key(&copy) || created.window_id != original.window_id {
        return None;
    }
    app.fieldkit
        .branch
        .lock()
        .begin(&browser, original, created)?;
    focus(app, window, &created.window_id);
    Some(Panel::new(t(
        "Branch started. The original tab is unchanged.",
    )))
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _: Tool,
    action: &str,
    _: &str,
) -> Panel {
    let browser = app.shown_state();
    if profile.is_incognito() || !browser.profiles.contains_key(profile) {
        return unavailable();
    }
    let state = &app.fieldkit.branch;
    observe(&mut state.lock(), &browser);
    if action.is_empty() {
        return state.lock().overview(&browser, profile);
    }
    let mut parts = action.splitn(3, ':');
    let verb = parts.next().unwrap_or_default();
    let Some(id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
        return unavailable();
    };
    let key = parts.next().unwrap_or_default();
    match verb {
        "start" => start(app, window, profile, key, id).unwrap_or_else(unavailable),
        "review" => state
            .lock()
            .branch(profile, id)
            .map_or_else(unavailable, |b| b.review(&browser, id)),
        "save" => save::save(app, profile, id),
        "close" => close::request(app, window, profile, id).await,
        "keep" | "go" => {
            let Some(tab) = browser.tab(key).filter(|t| ordinary(t, profile)) else {
                return unavailable();
            };
            {
                let mut guard = state.lock();
                let Some(branch) = guard
                    .branch(profile, id)
                    .filter(|b| b.members.contains_key(&tab.id))
                else {
                    return unavailable();
                };
                if verb == "keep" {
                    branch.members.remove(&tab.id);
                    return branch.review(&browser, id);
                }
            }
            if app
                .dispatch_action(Action::ActivateTab {
                    tab: tab.id.clone(),
                })
                .is_err()
            {
                return unavailable();
            }
            focus(app, window, &tab.window_id);
            Panel::default()
        }
        _ => unavailable(),
    }
}
