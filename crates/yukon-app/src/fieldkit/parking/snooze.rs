use std::collections::HashSet;

use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use yukon_state::actions::NewTab;
use yukon_ui::fieldkit::{Origin, Prompt, Request};

use super::*;

#[cfg(test)]
mod tests;
mod timer;
mod view;

pub(in crate::fieldkit) use timer::{Timer, start};

const MAX_SELECTION: usize = 24;
const STAMP: &str = "%Y-%m-%d %H:%M";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wake {
    at: i64,
    batch: String,
}

fn local_time(when: i64, zone: &TimeZone) -> Option<String> {
    let time = zone.to_datetime(Timestamp::from_millisecond(when).ok()?);
    Some(time.strftime(STAMP).to_string())
}

fn deadline(choice: &str, input: &str, now: i64, zone: &TimeZone) -> Option<i64> {
    let local = zone.to_datetime(Timestamp::from_millisecond(now).ok()?);
    let at = match choice {
        "evening" => local.date().at(18, 0, 0, 0),
        "tomorrow" => local.date().tomorrow().ok()?.at(9, 0, 0, 0),
        "custom" => {
            let input = input.trim();
            if !input.is_ascii() {
                return None;
            }
            if input.len() == 5 {
                let time = jiff::civil::Time::strptime("%H:%M", input).ok()?;
                if time.strftime("%H:%M").to_string() != input {
                    return None;
                }
                let date = if time > local.time() {
                    local.date()
                } else {
                    local.date().tomorrow().ok()?
                };
                date.to_datetime(time)
            } else {
                let time = DateTime::strptime(STAMP, input).ok()?;
                if time.strftime(STAMP).to_string() != input {
                    return None;
                }
                time
            }
        }
        _ => return None,
    };
    let when = zone
        .to_ambiguous_timestamp(at)
        .unambiguous()
        .ok()?
        .as_millisecond();
    (when > now).then_some(when)
}

fn available(state: &BrowserState, window: &WindowId, profile: &ProfileId) -> bool {
    in_scope(state, window, profile)
        && !AppCoordinator::private_workspace_locked_in(state, profile)
        && state.active_tab(window.as_str()).is_some_and(|tab| {
            &tab.profile_id == profile
                && !tab.is_incognito()
                && !AppCoordinator::private_tab_locked_in(state, &tab.id)
        })
}

fn destination(
    state: &BrowserState,
    item: &Parked,
    fallback: Option<&WindowId>,
) -> Option<WindowId> {
    let profile = &item.closed.tab.profile_id;
    if !item.owned_by(state, profile) || !crate::fieldkit::timeline::eligible(&item.closed.tab.url)
    {
        return None;
    }
    let original = &item.closed.window_id;
    if in_scope(state, original, profile) {
        return available(state, original, profile).then(|| original.clone());
    }
    fallback
        .into_iter()
        .chain(state.saved_windows().map(|w| &w.id))
        .find(|window| available(state, window, profile))
        .cloned()
}

pub(super) fn background_tab(
    state: &BrowserState,
    closed: &ClosedTab,
    ids: &IdGen,
    now: i64,
) -> Option<(BrowserState, TabId)> {
    let profile = &closed.tab.profile_id;
    let window = &closed.window_id;
    if !available(state, window, profile) {
        return None;
    }
    let index = closed.profile_index.map(|at| {
        state.windows[window]
            .tab_ids
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                state
                    .tabs
                    .get(*id)
                    .is_some_and(|tab| &tab.profile_id == profile)
            })
            .nth(at)
            .map_or(state.windows[window].tab_ids.len(), |(i, _)| i)
    });
    let group = closed
        .group
        .as_ref()
        .filter(|group| state.groups.contains_key(&group.id))
        .map(|group| group.id.clone());
    let action = Action::NewTab {
        window: window.clone(),
        tab: NewTab {
            background: true,
            index,
            group,
            require_profile: Some(profile.clone()),
            ..NewTab::restoring(closed.tab.clone())
        },
    };
    let (next, outcome) = state.reduce(action, now, ids).ok()?;
    if state.windows[window].active_tab() != next.windows[window].active_tab() {
        return None;
    }
    Some((next, outcome.tab?))
}

fn can_snooze(state: &BrowserState, origin: &Origin, tab: &Tab) -> bool {
    eligible(state, &origin.window, &origin.profile, tab)
        && tab.live.security != yukon_state::tabs::SecurityState::Dangerous
        && tab.live.navigation.is_none()
        && crate::fieldkit::timeline::eligible(&tab.url)
}

fn selected<'a>(state: &'a BrowserState, origin: &Origin, selection: &str) -> Option<Vec<&'a Tab>> {
    let mut keys = HashSet::new();
    for token in selection.split(',') {
        if token.len() != 64 || !keys.insert(token) || keys.len() > MAX_SELECTION {
            return None;
        }
    }
    let mut tabs = Vec::new();
    for tab in state.view_tabs(origin.window.as_str(), Some(&origin.profile)) {
        if can_snooze(state, origin, tab) && keys.remove(key(tab).as_str()) {
            tabs.push(tab.as_ref());
        }
    }
    keys.is_empty().then_some(tabs)
}

fn schedule(
    app: &AppCoordinator,
    origin: &Origin,
    selection: &str,
    when: i64,
    now: i64,
) -> Option<String> {
    let state = app.store.snapshot();
    if when <= now
        || Timestamp::from_millisecond(when).is_err()
        || !available(&state, &origin.window, &origin.profile)
        || app.curtain_active()
        || app.pages_end_with_the_app()
    {
        return None;
    }
    let tabs = selected(&state, origin, selection)?;
    let shown = app.shown_family(&state);
    if tabs
        .iter()
        .any(|tab| shown.contains(&tab.id) || app.tab_in_use(tab))
    {
        return None;
    }
    let ids = app.store.ids();
    let wake = Wake {
        at: when,
        batch: ids.next("snooze"),
    };
    let mut next = state.as_ref().clone();
    for tab in &tabs {
        next = parked_until(&next, tab, ids, now, Some(wake.clone()))?;
    }
    let targets = tabs.iter().map(|tab| tab.id.clone()).collect::<Vec<_>>();
    if app.without_typed_text(targets).len() != tabs.len()
        || !Arc::ptr_eq(&state, &app.store.snapshot())
    {
        return None;
    }
    for tab in tabs {
        unload(app, tab)?;
    }
    app.store
        .edit(|base| std::ptr::eq(base, state.as_ref()).then(|| (next.clone(), ())))?;
    app.store.flush_soon();
    app.schedule_memory_trim();
    start(app);
    Some(wake.batch)
}

fn change(
    state: &BrowserState,
    origin: &Origin,
    choice: &str,
    token: &str,
    ids: &IdGen,
    now: i64,
) -> Option<BrowserState> {
    if !available(state, &origin.window, &origin.profile) {
        return None;
    }
    let mut shelf = Shelf::load(state)?;
    let mut next = state.clone();
    let mut matched = false;
    for item in &mut shelf.entries {
        let Some(wake) = &item.wake else { continue };
        if !item.owned_by(state, &origin.profile) {
            continue;
        }
        match choice {
            "keep" if item.closed.id.as_str() == token => {
                item.wake = None;
                shelf.save(&mut next)?;
                return Some(next);
            }
            "early" if item.closed.id.as_str() == token => {}
            "undo" if wake.batch == token => {}
            _ => continue,
        }
        let window = destination(&next, item, Some(&origin.window))?;
        next = restore_entry(
            &next,
            &window,
            &origin.profile,
            item.closed.id.as_str(),
            ids,
            now,
            choice == "undo",
        )?;
        matched = true;
    }
    matched.then_some(next)
}

pub(in crate::fieldkit) async fn run(app: &AppCoordinator, request: &Request) -> Panel {
    if !app.accepts_tool(request) || app.pages_end_with_the_app() || app.holds_windows() {
        return Panel::new(t("Reopen this tool from a new tab."));
    }
    start(app);
    jiff::tz::reset_system_time_zone_cache();
    let zone = TimeZone::system();
    view::handle(app, request, now_ms(), &zone).unwrap_or_else(|| {
        view::list(
            &app.store.snapshot(),
            &request.origin,
            &zone,
            "",
            0,
            0,
            t("These tabs changed. Select them again."),
        )
        .unwrap_or_else(|| Panel::new(t("Could not read the parking shelf.")))
    })
}
