use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use yukon_state::omnibox::url::host_of;
use yukon_state::tabs::Tab;
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool, safe_url};
use crate::coordinator::{AppCoordinator, ShellEffect};
use crate::webkit::site_data::resolve_domains_with_engine;

mod panel;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    separate: HashMap<TabId, (ProfileId, u64, i64)>,
    tokens: RandomState,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.separate.retain(|_, (owner, _, _)| !remove(owner));
}

fn eligible<'a>(browser: &'a BrowserState, profile: &ProfileId) -> impl Iterator<Item = &'a Tab> {
    browser
        .saved_windows()
        .filter(move |w| w.kind == WindowKind::Main && w.profile_id == *profile)
        .flat_map(move |w| {
            w.tab_ids
                .iter()
                .filter_map(move |id| browser.tabs.get(id).filter(|tab| tab.window_id == w.id))
        })
        .map(AsRef::as_ref)
        .filter(move |tab: &&Tab| {
            tab.profile_id == *profile
                && !tab.is_incognito()
                && !tab.live.peek
                && !tab.shows_new_tab()
                && safe_url(&tab.url)
        })
}

struct Page<'a> {
    tab: &'a Tab,
    site: String,
    token: u64,
    separate: bool,
}

struct Island {
    members: Vec<usize>,
    token: u64,
}

struct Plan<'a> {
    pages: Vec<Page<'a>>,
    islands: Vec<Island>,
}

fn representative(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

fn components(pages: &[Page<'_>]) -> Vec<Vec<usize>> {
    let mut parents: Vec<_> = (0..pages.len()).collect();
    let mut sites = HashMap::new();
    let by_tab: HashMap<_, _> = pages
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.separate)
        .map(|(i, p)| (&p.tab.id, i))
        .collect();
    for (i, page) in pages.iter().enumerate().filter(|(_, p)| !p.separate) {
        let tab = page.tab;
        let site = sites.insert((&tab.container_id, &page.site), i);
        let opener = tab
            .link_opener_id
            .as_ref()
            .or(tab.opener_id.as_ref())
            .and_then(|id| by_tab.get(id))
            .copied()
            .filter(|&j| pages[j].tab.container_id == tab.container_id);
        for j in site.into_iter().chain(opener) {
            let a = representative(&mut parents, i);
            let b = representative(&mut parents, j);
            parents[a.max(b)] = a.min(b);
        }
    }
    let mut groups = vec![Vec::new(); pages.len()];
    for i in 0..pages.len() {
        groups[representative(&mut parents, i)].push(i);
    }
    groups.retain(|group| !group.is_empty());
    groups.sort_by_key(|group| group.len() == 1);
    groups
}

impl State {
    fn prune(&mut self, browser: &BrowserState) {
        self.separate.retain(|id, (profile, generation, created)| {
            browser.tabs.get(id).is_some_and(|tab| {
                !tab.is_incognito()
                    && tab.profile_id == *profile
                    && tab.profile_generation == *generation
                    && tab.created_at == *created
            })
        });
    }

    fn plan<'a>(
        &self,
        browser: &'a BrowserState,
        window: &WindowId,
        profile: &ProfileId,
        domains: &HashMap<String, String>,
    ) -> Plan<'a> {
        let mut pages: Vec<_> = eligible(browser, profile)
            .map(|tab| {
                let host = host_of(&tab.url);
                let site = domains.get(&host).cloned().unwrap_or(host);
                let separate = self.separate.contains_key(&tab.id);
                let token = self.tokens.hash_one((
                    window,
                    profile,
                    &tab.id,
                    &tab.window_id,
                    tab.created_at,
                    tab.profile_generation,
                    &tab.container_id,
                    &tab.url,
                    separate,
                ));
                Page {
                    tab,
                    site,
                    token,
                    separate,
                }
            })
            .collect();
        pages.sort_by_key(|page| page.tab.window_id != *window);
        let islands = components(&pages)
            .into_iter()
            .map(|members| {
                let tokens: Vec<_> = members.iter().map(|&i| pages[i].token).collect();
                Island {
                    token: self.tokens.hash_one(tokens),
                    members,
                }
            })
            .collect();
        Plan { pages, islands }
    }

    fn detach(&mut self, tab: &Tab) {
        self.separate.insert(
            tab.id.clone(),
            (
                tab.profile_id.clone(),
                tab.profile_generation,
                tab.created_at,
            ),
        );
    }

    fn apply(&mut self, plan: &Plan<'_>, verb: &str, token: u64) -> Option<usize> {
        if verb == "split" {
            let island = plan
                .islands
                .iter()
                .find(|g| g.token == token && g.members.len() > 1)?;
            for &index in &island.members {
                self.detach(plan.pages[index].tab);
            }
            return island.members.first().copied();
        }
        let index = plan.pages.iter().position(|page| page.token == token)?;
        let page = &plan.pages[index];
        match verb {
            "detach"
                if plan
                    .islands
                    .iter()
                    .any(|island| island.members.len() > 1 && island.members.contains(&index)) =>
            {
                self.detach(page.tab)
            }
            "restore" if page.separate => {
                self.separate.remove(&page.tab.id);
            }
            _ => return None,
        }
        Some(index)
    }
}

fn changed() -> Panel {
    let mut panel = Panel::new(t("The open tabs changed. Refresh the islands."));
    panel.rows.push(Row::new("", "").button(t("Refresh"), ""));
    panel
}

fn activate(app: &AppCoordinator, window: &WindowId, tab: &Tab) -> Option<()> {
    app.dispatch_action(Action::ActivateTab {
        tab: tab.id.clone(),
    })
    .ok()?;
    if tab.window_id != *window {
        app.dispatch_action(Action::FocusWindow {
            window: tab.window_id.clone(),
        })
        .ok()?;
        app.effect(ShellEffect::FocusWindow {
            window: tab.window_id.clone(),
        });
    }
    app.mark_dirty();
    Some(())
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let generation = app.fieldkit.generation();
    let before = app.shown_state();
    let origin = before
        .active_tab(window.as_str())
        .map(|tab| (tab.id.clone(), tab.page.nav_seq));
    let hosts = eligible(&before, profile)
        .map(|tab| host_of(&tab.url))
        .collect::<Vec<_>>();
    drop(before);
    let domains = match app.engine() {
        Some(engine) if hosts.len() > 1 && !action.starts_with("switch:") => {
            resolve_domains_with_engine(engine, hosts).await
        }
        _ => HashMap::new(),
    };
    let browser = app.shown_state();
    if generation != app.fieldkit.generation()
        || !browser.active_tab(window.as_str()).is_some_and(|tab| {
            origin
                .as_ref()
                .is_some_and(|(id, nav)| &tab.id == id && tab.page.nav_seq == *nav)
                && tab.profile_id == *profile
                && !tab.is_incognito()
                && !tab.live.peek
        })
    {
        return changed();
    }
    let mut state = app.fieldkit.islands.lock();
    state.prune(&browser);
    let plan = state.plan(&browser, window, profile, &domains);
    if action.is_empty() {
        return plan.panel(window, 0);
    }
    let (verb, raw) = action.split_once(':').unwrap_or_default();
    let Ok(token) = raw.parse::<u64>() else {
        return changed();
    };
    if verb == "page" {
        return usize::try_from(token)
            .map_or_else(|_| changed(), |offset| plan.panel(window, offset));
    }
    if verb == "switch" {
        drop(state);
        if browser.focus_order.first() != Some(window)
            || !plan
                .pages
                .iter()
                .find(|page| page.token == token)
                .is_some_and(|page| activate(app, window, page.tab).is_some())
        {
            return changed();
        }
        return Panel::default();
    }
    let Some(index) = state.apply(&plan, verb, token) else {
        return changed();
    };
    state
        .plan(&browser, window, profile, &domains)
        .reveal(window, index)
}
