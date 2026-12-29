use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use yukon_state::windows::WindowKind;
use yukon_state::{Action, ActionError, BrowserState, BrowserStore, ProfileId, WindowId};
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool};
use crate::coordinator::AppCoordinator;
use moment::Moment;

mod capture;
pub(super) use capture::{eligible, workbench_layout};
mod moment;

#[cfg(test)]
mod tests;

const MAX_MOMENTS: usize = 64;
const BUDGET: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub(super) struct State {
    entries: VecDeque<Arc<Moment>>,
    serial: u64,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.entries.retain(|e| !remove(&e.profile));
}

pub(super) fn observe_timeline(state: &mut State, browser: &BrowserState, now_ms: i64) {
    state
        .entries
        .retain(|entry| browser.profiles.contains_key(&entry.profile));
    let mut by_profile = HashMap::new();
    for window in browser
        .window_order
        .iter()
        .filter_map(|id| browser.windows.get(id))
    {
        let profile = &window.profile_id;
        if window.kind != WindowKind::Main
            || profile.is_incognito()
            || !browser.profiles.contains_key(profile)
        {
            continue;
        }
        let previous = state
            .entries
            .iter()
            .find(|m| &m.profile == profile)
            .and_then(|m| {
                m.windows
                    .iter()
                    .find(|(_, l)| l.window.as_ref() == Some(&window.id))
            })
            .map(|(_, l)| l);
        if let Some(layout) = capture::layout(browser, window, previous) {
            by_profile
                .entry(profile.clone())
                .or_insert_with(Vec::new)
                .push((window.frame, layout));
        }
    }
    for (profile, windows) in by_profile {
        let focused = browser.focus_order.iter().find_map(|id| {
            windows
                .iter()
                .position(|(_, layout)| layout.window.as_ref() == Some(id))
        });
        if state
            .entries
            .iter()
            .find(|m| m.profile == profile)
            .is_some_and(|m| {
                m.focused == focused
                    && m.windows.len() == windows.len()
                    && m.windows.iter().zip(&windows).all(|(a, b)| a.1 == b.1)
            })
        {
            continue;
        }
        state.serial += 1;
        let entry = Moment {
            serial: state.serial,
            at: now_ms,
            profile,
            focused,
            windows,
        };
        let mut bytes = entry.weight();
        if bytes > BUDGET {
            continue;
        }
        let keep = state
            .entries
            .iter()
            .take(MAX_MOMENTS - 1)
            .take_while(|m| {
                bytes += m.weight();
                bytes <= BUDGET
            })
            .count();
        state.entries.truncate(keep);
        state.entries.push_front(Arc::new(entry));
    }
}

fn restore(
    store: &BrowserStore,
    source: &WindowId,
    profile: &ProfileId,
    moment: &Moment,
) -> Result<(), ActionError> {
    store
        .dispatch_batch_with(|tx| {
            let browser = store.snapshot();
            if !browser
                .windows
                .get(source)
                .is_some_and(|w| w.kind == WindowKind::Main && &w.profile_id == profile)
                || !moment.available(&browser, profile)
            {
                return Err(ActionError::Invalid(
                    "the session snapshot is no longer available",
                ));
            }
            let history = browser
                .history_of(profile)
                .ok_or(ActionError::Invalid("missing history"))?;
            let mut focus = None;
            for (index, (frame, layout)) in moment.windows.iter().enumerate() {
                let mut layout = layout.clone();
                for tab in &mut layout.tabs {
                    tab.title = title(history, &tab.url);
                }
                let window = add_window(tx, profile, *frame, layout)?;
                if Some(index) == moment.focused {
                    focus = Some(window);
                }
            }
            if let Some(window) = focus {
                tx.run_batch_action(Action::FocusWindow { window })?;
            }
            Ok(())
        })
        .map(|_| ())
}

pub(super) fn add_window(
    tx: &mut yukon_state::actions::Tx<'_>,
    profile: &ProfileId,
    frame: Option<yukon_state::model::Frame>,
    layout: yukon_state::saved_layout::SavedLayout,
) -> Result<WindowId, ActionError> {
    let opened = tx.run_batch_action(Action::OpenWindow {
        kind: WindowKind::Main,
        profile: Some(profile.clone()),
        url: None,
        frame,
    })?;
    let window = opened
        .window
        .clone()
        .ok_or(ActionError::Invalid("missing restored window"))?;
    let blank = opened
        .tab
        .clone()
        .ok_or(ActionError::Invalid("missing new tab"))?;
    tx.run_batch_action(Action::RestoreLayout {
        window: window.clone(),
        layout: Box::new(layout),
        close_others: false,
    })?;
    tx.run_batch_action(Action::ForgetTabs { tabs: vec![blank] })?;
    Ok(window)
}

fn title(history: &yukon_state::history::History, url: &str) -> String {
    history
        .get(url)
        .filter(|visit| visit.url == url && !visit.title.is_empty())
        .map(|visit| visit.title.as_str())
        .unwrap_or(url)
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}

fn preview(entries: &[Arc<Moment>], index: usize, browser: &BrowserState) -> Panel {
    let entry = &entries[index];
    let mut panel = Panel::new(t(
        "Restoring opens new windows and leaves current tabs in place.",
    ));
    let mut header = Row::new(format!("●  {}", entry.stamp()), entry.summary())
        .button(t("Restore windows"), format!("restore:{}", entry.serial));
    if let Some(older) = entries.get(index + 1) {
        header = header.button(t("Earlier"), format!("view:{}", older.serial));
    }
    if index > 0 {
        header = header.button(t("Later"), format!("view:{}", entries[index - 1].serial));
    }
    panel.rows.push(header);
    let history = browser.history_of(&entry.profile);
    for (number, (_, layout)) in entry.windows.iter().enumerate() {
        let mut row = Row::new(
            format!(
                "{}{} {}",
                if entry.focused == Some(number) {
                    "●  "
                } else {
                    ""
                },
                t("Window"),
                number + 1
            ),
            format!(
                "{} {}  ·  {} {}",
                t("Tabs"),
                layout.tabs.len(),
                t("Split views"),
                layout.splits.len()
            ),
        );
        if number == 0 {
            row = row.button(t("All moments"), "");
        }
        panel.rows.push(row);
        for (i, tab) in layout.tabs.iter().enumerate() {
            let title = history.map(|h| title(h, &tab.url)).unwrap_or_default();
            let marker = if layout.active == Some(i) {
                "●"
            } else {
                "○"
            };
            let address = tab.url.chars().take(180).collect::<String>();
            panel
                .rows
                .push(Row::new(format!("{marker}  {title}"), address).depth(1));
        }
    }
    panel
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let browser = app.shown_state();
    let mut entries: Vec<_> = app
        .fieldkit
        .timeline
        .lock()
        .entries
        .iter()
        .filter(|entry| &entry.profile == profile)
        .cloned()
        .collect();
    entries.retain(|entry| entry.available(&browser, profile));
    if entries.is_empty() {
        return Panel::new(t(
            "No moments yet. Visit a page in this profile to start the timeline.",
        ));
    }
    let mut message = t("This session only. Choose a moment to preview its windows and tabs.");
    if !action.is_empty() {
        let selected = action.split_once(':').and_then(|(verb, value)| {
            let serial = value.parse::<u64>().ok()?;
            let index = entries.iter().position(|m| m.serial == serial)?;
            Some((verb, index))
        });
        message = match selected {
            Some(("view", index)) => return preview(&entries, index, &browser),
            Some(("restore", index)) => {
                if restore(app.store(), window, profile, &entries[index]).is_ok() {
                    t("Restored in new windows. Your original tabs are still open.")
                } else {
                    t("Could not restore this moment. Your windows are unchanged.")
                }
            }
            _ => t("This moment is no longer available."),
        };
    }
    let mut panel = Panel::new(message);
    for (index, entry) in entries.iter().enumerate() {
        let marker = if index == 0 { "●" } else { "○" };
        let label = entry.label(entries.get(index + 1).map(Arc::as_ref));
        panel.rows.push(
            Row::new(
                format!("{marker}  {}  ·  {label}", entry.stamp()),
                entry.summary(),
            )
            .button(t("Preview"), format!("view:{}", entry.serial))
            .button(t("Restore windows"), format!("restore:{}", entry.serial)),
        );
    }
    panel
}
