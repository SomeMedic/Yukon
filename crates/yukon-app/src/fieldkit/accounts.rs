use std::collections::{BTreeMap, HashSet};

use super::{Panel, Row, Tool, ghost};
use crate::coordinator::AppCoordinator;
use yukon_state::actions::{NewTab, NewTabSource};
use yukon_state::tabs::{Tab, TabAccount};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserState, ProfileId, WindowId};
use yukon_ui::i18n::t;

#[derive(Default)]
pub(super) struct State {
    opening: HashSet<WindowId>,
}

struct Account<'a> {
    identity: &'a TabAccount,
    recent: &'a Tab,
    last: &'a Tab,
    count: usize,
}

fn accounts<'a>(
    state: &'a BrowserState,
    window: &WindowId,
    profile: &ProfileId,
) -> Option<Vec<Account<'a>>> {
    let host = state.window(window.as_str()).filter(|w| {
        w.kind == WindowKind::Main && w.profile_id == *profile && !profile.is_incognito()
    })?;
    let mut accounts = BTreeMap::new();
    for tab in host.tab_ids.iter().filter_map(|id| state.tab(id.as_str())) {
        let Some(identity) = tab.live.account.as_ref() else {
            continue;
        };
        if !tab.is_ghost() || tab.profile_id != *profile || tab.window_id != *window {
            continue;
        }
        let row = accounts.entry(identity.number).or_insert(Account {
            identity,
            recent: tab,
            last: tab,
            count: 0,
        });
        if row.identity.id != identity.id {
            return None;
        }
        if tab.last_active_at >= row.recent.last_active_at {
            row.recent = tab;
        }
        row.last = tab;
        row.count += 1;
    }
    Some(accounts.into_values().collect())
}

fn plan(rows: &[Account<'_>], action: &str, input: &str) -> Option<NewTab> {
    let (source, url, after) = if action == "open" {
        let url = ghost::address(input)?;
        let site = yukon_state::engines::site_of(&url)?;
        let after = rows
            .iter()
            .rev()
            .find(|row| row.identity.site == site)
            .map(|row| row.last.id.clone());
        (NewTabSource::NewAccount, url, after)
    } else {
        let (intent, id) = action.split_once(':')?;
        let row = rows.iter().find(|row| row.identity.id.as_str() == id)?;
        let source = match intent {
            "new" => NewTabSource::NewAccount,
            "reuse" => NewTabSource::JoinAccount,
            _ => return None,
        };
        let url = if input.trim().is_empty() {
            ghost::address(&row.identity.site)?
        } else {
            let url = ghost::address(input)?;
            if yukon_state::engines::site_of(&url)? != row.identity.site {
                return None;
            }
            url
        };
        (source, url, Some(row.last.id.clone()))
    };
    Some(NewTab {
        source,
        url: Some(url),
        after,
        ..NewTab::default()
    })
}

fn panel(rows: &[Account<'_>]) -> Panel {
    let mut panel = Panel::new(t(
        "New account starts a separate temporary session. Another tab uses the selected login. Closing its last tab clears the session. Pop-ups and downloads are blocked.",
    ));
    for row in rows {
        let account = row.identity;
        let id = &account.id;
        panel.rows.push(
            Row::new(
                format!("{} · {}", account.badge(), account.site),
                format!("{} · {}", t("Open tabs"), row.count),
            )
            .button(t("Show tab"), format!("show:{id}"))
            .button(t("Another tab"), format!("reuse:{id}"))
            .button(t("New account"), format!("new:{id}")),
        );
    }
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _: Tool,
    action: &str,
    input: &str,
) -> Panel {
    if !app.offers_webkit() {
        return Panel::new(t("Separate accounts require native WebKit on macOS."));
    }
    let state = app.store().snapshot();
    let Some(rows) = accounts(&state, window, profile) else {
        return Panel::new(t("Use a regular window for separate accounts."));
    };
    if action.is_empty() {
        return panel(&rows);
    }
    if let Some(id) = action.strip_prefix("show:") {
        if let Some(row) = rows.iter().find(|row| row.identity.id.as_str() == id) {
            let _ = app.dispatch_action(Action::ActivateTab {
                tab: row.recent.id.clone(),
            });
        }
        return panel(&rows);
    }
    let Some(spec) = plan(&rows, action, input) else {
        return Panel::new(if action == "open" {
            t("Enter an HTTP or HTTPS address without credentials.")
        } else {
            t("Choose an open account and enter an address for the same site, or leave it blank.")
        });
    };
    if !app.fieldkit.accounts.lock().opening.insert(window.clone()) {
        return Panel::new(t("Opening account…"));
    }
    let opened = ghost::open_isolated(app, window, profile, spec);
    app.fieldkit.accounts.lock().opening.remove(window);
    if opened.is_none() {
        return Panel::new(t(
            "Could not create an isolated web view. Nothing was loaded.",
        ));
    }
    let state = app.store().snapshot();
    panel(&accounts(&state, window, profile).unwrap_or_default())
}

#[cfg(test)]
mod tests;
