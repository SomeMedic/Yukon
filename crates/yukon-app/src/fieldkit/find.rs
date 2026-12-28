mod page;

use self::page::{Page, Source, eligible, owner};
use super::{Panel, Row, Tool};
use crate::coordinator::{AppCoordinator, ShellEffect};
use futures::{StreamExt, stream};
use std::collections::HashMap;
use yukon_state::{Action, ProfileId, WindowId};
use yukon_ui::i18n::{t, tf};

const PAGE_SIZE: usize = 24;
const CONCURRENCY: usize = 4;

#[derive(Default)]
pub(super) struct State {
    serial: u64,
    sessions: HashMap<WindowId, Session>,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.sessions.retain(|_, s| !remove(&s.profile));
}

struct Session {
    serial: u64,
    profile: ProfileId,
    query: String,
    summary: String,
    groups: Vec<Group>,
}

#[derive(Clone)]
struct Group {
    source: Source,
    title: String,
    page: Page,
    first: usize,
}

fn changed() -> Panel {
    Panel::new(t("The page or search changed. Search again."))
}

impl State {
    fn begin(&mut self, window: &WindowId, profile: &ProfileId, query: &str) -> u64 {
        self.serial += 1;
        self.sessions.insert(
            window.clone(),
            Session {
                serial: self.serial,
                profile: profile.clone(),
                query: query.to_owned(),
                summary: String::new(),
                groups: Vec::new(),
            },
        );
        self.serial
    }

    fn session(
        &mut self,
        window: &WindowId,
        profile: &ProfileId,
        serial: u64,
    ) -> Option<&mut Session> {
        self.sessions
            .get_mut(window)
            .filter(|s| s.serial == serial && s.profile == *profile)
    }
}

impl Session {
    fn overview(&self, first: usize) -> Panel {
        let mut panel = Panel::new(self.summary.clone());
        for (index, group) in self.groups.iter().enumerate().skip(first).take(PAGE_SIZE) {
            let mut row = Row::new(
                format!(
                    "{} · {}{}",
                    group.title,
                    group.page.count,
                    if group.page.clipped { "+" } else { "" }
                ),
                group.page.samples[0].excerpt.clone(),
            )
            .button(
                t("Go to match"),
                format!("{}/go/{index}/{}", self.serial, group.first),
            );
            if group.page.count > 1 {
                row = row.button(t("View matches"), format!("{}/view/{index}/0", self.serial));
            }
            panel.rows.push(row);
        }
        self.paginate(&mut panel, first, self.groups.len(), None);
        panel
    }

    fn details(&self, index: usize) -> Panel {
        let group = &self.groups[index];
        let mut panel = Panel::new(group.title.clone());
        for (offset, sample) in group.page.samples.iter().enumerate() {
            let n = group.first + offset;
            panel.rows.push(
                Row::new(
                    format!("{} / {}", n + 1, group.page.count),
                    sample.excerpt.clone(),
                )
                .button(t("Go to match"), format!("{}/go/{index}/{n}", self.serial)),
            );
        }
        self.paginate(&mut panel, group.first, group.page.count, Some(index));
        panel
    }

    fn paginate(&self, panel: &mut Panel, first: usize, total: usize, index: Option<usize>) {
        if index.is_none() && total <= PAGE_SIZE {
            return;
        }
        let route = index.map_or_else(|| "tabs/0".to_owned(), |i| format!("view/{i}"));
        let mut row = Row::new(
            format!("{}–{} / {total}", first + 1, (first + PAGE_SIZE).min(total)),
            "",
        );
        if let Some(i) = index {
            row = row.button(
                t("All matching tabs"),
                format!("{}/tabs/0/{}", self.serial, i / PAGE_SIZE * PAGE_SIZE),
            );
        }
        if first >= PAGE_SIZE {
            row = row.button(
                t("Previous results"),
                format!("{}/{route}/{}", self.serial, first - PAGE_SIZE),
            );
        }
        if first + PAGE_SIZE < total {
            row = row.button(
                t("More results"),
                format!("{}/{route}/{}", self.serial, first + PAGE_SIZE),
            );
        }
        panel.rows.push(row);
    }
}

async fn search(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    query: &str,
) -> Panel {
    let Some(owner) = owner(app, profile) else {
        return Panel::new(t("No loaded web pages in this profile."));
    };
    let browser = app.shown_state();
    let Some(origin) = browser
        .active_tab(window.as_str())
        .map(|tab| tab.id.clone())
    else {
        return changed();
    };
    let tabs: Vec<_> = browser
        .tabs
        .values()
        .filter(|tab| browser.windows.contains_key(&tab.window_id) && eligible(tab, profile))
        .map(|tab| tab.id.clone())
        .collect();
    if tabs.is_empty() {
        return Panel::new(t("No loaded web pages in this profile."));
    }
    let serial = {
        let mut state = app.fieldkit.find.lock();
        state.sessions.retain(|id, session| {
            browser
                .window(id.as_str())
                .is_some_and(|w| w.profile_id == session.profile)
        });
        state.begin(window, profile, query)
    };
    drop(browser);
    let current = || {
        app.store()
            .snapshot()
            .active_tab(window.as_str())
            .is_some_and(|tab| {
                tab.id == origin
                    && tab.profile_id == *profile
                    && !tab.is_incognito()
                    && yukon_state::tabs::is_new_tab_url(&tab.url)
            })
            && app
                .fieldkit
                .find
                .lock()
                .session(window, profile, serial)
                .is_some()
    };
    let mut scans = stream::iter(tabs.into_iter().map(|tab| async move {
        if !current() {
            return None;
        }
        let source = Source::current(app, &tab, profile, owner)?;
        let page = source.scan(app, query, 0, 1, None, None).await?;
        if Source::current(app, &tab, profile, owner)? != source {
            return None;
        }
        let title = if page.count == 0 {
            String::new()
        } else {
            app.store()
                .snapshot()
                .tab(tab.as_str())?
                .display_title()
                .chars()
                .take(96)
                .collect()
        };
        Some(Group {
            source,
            page,
            title,
            first: 0,
        })
    }))
    .buffered(CONCURRENCY);
    let mut groups = Vec::new();
    let mut incomplete = false;
    let mut scanned = 0;
    let mut count = 0;
    while let Some(result) = scans.next().await {
        if !current() {
            return changed();
        }
        let Some(group) = result else {
            incomplete = true;
            continue;
        };
        scanned += 1;
        incomplete |= group.page.clipped;
        count += group.page.count;
        if group.page.count > 0 {
            groups.push(group);
        }
    }
    let mut state = app.fieldkit.find.lock();
    let Some(session) = state.session(window, profile, serial) else {
        return changed();
    };
    session.summary = tf(
        "Matches: {count} · Tabs with matches: {hits} / {scanned}",
        &[
            ("count", &count.to_string()),
            ("hits", &groups.len().to_string()),
            ("scanned", &scanned.to_string()),
        ],
    );
    if incomplete {
        session.summary.push(' ');
        session.summary.push_str(t(
            "Some pages could only be searched in part or were unavailable.",
        ));
    }
    session.groups = groups;
    session.overview(0)
}

async fn follow(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    action: &str,
) -> Option<Panel> {
    let mut parts = action.split('/');
    let serial = parts.next()?.parse().ok()?;
    let verb = parts.next()?;
    let index: usize = parts.next()?.parse().ok()?;
    let first: usize = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let (query, group) = {
        let mut state = app.fieldkit.find.lock();
        let session = state.session(window, profile, serial)?;
        if verb == "tabs" {
            return (first < session.groups.len()).then(|| session.overview(first));
        }
        (session.query.clone(), session.groups.get(index)?.clone())
    };
    let source = &group.source;
    let owner = owner(app, profile)?;
    if first >= group.page.count || Source::current(app, &source.tab, profile, owner)? != *source {
        return None;
    }
    let origin = app
        .store()
        .snapshot()
        .active_tab(window.as_str())?
        .id
        .clone();
    let (limit, jump) = match verb {
        "go" => (
            1,
            Some(group.page.samples.get(first.checked_sub(group.first)?)?),
        ),
        "view" => (PAGE_SIZE, None),
        _ => return None,
    };
    let page = source
        .scan(app, &query, first, limit, Some(&group.page), jump)
        .await?;
    let browser = app.shown_state();
    if browser.active_tab(window.as_str())?.id != origin
        || browser.window(window.as_str())?.profile_id != *profile
        || Source::current(app, &source.tab, profile, owner)? != *source
    {
        return None;
    }
    let panel = {
        let mut state = app.fieldkit.find.lock();
        let session = state.session(window, profile, serial)?;
        if jump.is_none() {
            let updated = session.groups.get_mut(index)?;
            updated.page = page;
            updated.first = first;
            return Some(session.details(index));
        }
        session.overview(index / PAGE_SIZE * PAGE_SIZE)
    };
    if browser.focus_order.first() != Some(window) {
        return None;
    }
    app.dispatch_action(Action::ActivateTab {
        tab: source.tab.clone(),
    })
    .ok()?;
    if source.window != *window {
        app.dispatch_action(Action::FocusWindow {
            window: source.window.clone(),
        })
        .ok()?;
        app.effect(ShellEffect::FocusWindow {
            window: source.window.clone(),
        });
    }
    app.mark_dirty();
    Some(panel)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    if action.is_empty() || action == "search" {
        app.fieldkit.find.lock().sessions.remove(window);
        let query = input.trim();
        if action.is_empty() || query.is_empty() {
            return Panel::new(t(
                "Search text on loaded web pages in this profile. Sleeping tabs stay asleep.",
            ));
        }
        if query.chars().count() > 160 {
            return Panel::new(t("Enter up to 160 characters."));
        }
        return search(app, window, profile, query).await;
    }
    follow(app, window, profile, action)
        .await
        .unwrap_or_else(changed)
}
