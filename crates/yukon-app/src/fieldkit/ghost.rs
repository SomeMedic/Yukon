use std::collections::HashSet;

use super::{Panel, Row, Tool};
use crate::coordinator::AppCoordinator;
use crate::webkit::page;
use yukon_state::actions::{NewTab, NewTabSource};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

#[derive(Default)]
pub(super) struct State {
    opening: HashSet<WindowId>,
}

fn address(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() || input.starts_with('/') {
        return None;
    }
    let candidate = if input.starts_with("https://") || input.starts_with("http://") {
        input.to_owned()
    } else if !input.contains(':') {
        format!("https://{input}")
    } else {
        return None;
    };
    if !super::safe_url(&candidate) {
        return None;
    }
    let url = url::Url::parse(&candidate).ok()?;
    (url.as_str().len() <= 8192).then(|| url.into())
}

fn open(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    url: String,
) -> Option<TabId> {
    if !app.offers_webkit() || profile.is_incognito() {
        return None;
    }
    let id = app
        .dispatch_quietly(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                source: NewTabSource::Ghost,
                url: Some(url),
                profile: Some(profile.clone()),
                require_profile: Some(profile.clone()),
                ..NewTab::default()
            },
        })?
        .tab?;
    let state = app.store().snapshot();
    let isolated = state.tab(id.as_str()).is_some_and(|tab| {
        tab.is_ghost() && &tab.window_id == window && &tab.profile_id == profile
    }) && app.engine_tab(&id).is_none()
        && app.materialize_webkit(&state, &id)
        && page::profile_of(&id).as_ref() == Some(&page::ghost_profile(&id));
    if !isolated {
        app.close_webkit_page(&id);
        app.dispatch_quietly(Action::ForgetTabs { tabs: vec![id] });
        app.mark_dirty();
        return None;
    }
    app.mark_dirty();
    Some(id)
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
        return Panel::new(t("Ghost Tabs require native WebKit on macOS."));
    }
    let state = app.store().snapshot();
    let Some(host) = state.window(window.as_str()).filter(|w| {
        w.kind == WindowKind::Main && w.profile_id == *profile && !profile.is_incognito()
    }) else {
        return Panel::new(t("Use a regular window for Ghost Tabs."));
    };
    if action == "open" {
        let Some(url) = address(input) else {
            return Panel::new(t("Enter an HTTP or HTTPS address without credentials."));
        };
        if !app.fieldkit.ghost.lock().opening.insert(window.clone()) {
            return Panel::new(t("Opening a Ghost Tab…"));
        }
        let opened = open(app, window, profile, url).is_some();
        app.fieldkit.ghost.lock().opening.remove(window);
        if !opened {
            return Panel::new(t(
                "Could not create an isolated web view. Nothing was loaded.",
            ));
        }
    } else if let Some(id) = action.strip_prefix("show:")
        && let Some(tab) = state.tab(id).filter(|tab| {
            tab.is_ghost()
                && tab.profile_id == *profile
                && tab.window_id == *window
                && host.tab_ids.contains(&tab.id)
        })
    {
        let _ = app.dispatch_action(Action::ActivateTab {
            tab: tab.id.clone(),
        });
    }
    let mut panel = Panel::new(t(
        "Each tab uses a separate temporary WebKit store. Closing the tab clears its cookies and site data. Pop-ups and downloads are blocked.",
    ));
    let state = app.store().snapshot();
    if let Some(host) = state.window(window.as_str()) {
        for tab in host
            .tab_ids
            .iter()
            .filter_map(|id| state.tab(id.as_str()))
            .filter(|tab| tab.is_ghost() && tab.profile_id == *profile && tab.window_id == *window)
        {
            panel.rows.push(
                Row::new(tab.own_title(), t("Temporary session"))
                    .button(t("Show tab"), format!("show:{}", tab.id)),
            );
        }
    }
    panel
}

#[cfg(test)]
mod tests;
