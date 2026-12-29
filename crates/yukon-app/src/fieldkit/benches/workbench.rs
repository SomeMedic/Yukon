use serde::{Deserialize, Serialize};
use yukon_state::saved_layout::MAX_LAYOUT_TABS;
use yukon_state::windows::WindowKind;
use yukon_state::{Action, ActionError, BrowserStore, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use crate::plugins::v3::host::layout::MAX_LAYOUT_NAME_BYTES;

use super::{
    archive, timeline,
    window::{Window, valid_frame},
};

const SCHEMA: u8 = 1;
const MAX_WINDOWS: usize = 24;
const MAX_TABS: usize = 1000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Workbench {
    version: u8,
    owner: String,
    pub name: String,
    pub at: i64,
    pub focused: usize,
    pub windows: Vec<Window>,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 80
        && !name.chars().any(char::is_control)
}

impl Workbench {
    pub fn tab_count(&self) -> usize {
        self.windows.iter().map(|w| w.layout.tabs.len()).sum()
    }

    pub fn valid(&self, owner: &str) -> bool {
        self.version == SCHEMA
            && self.owner == owner
            && valid_name(&self.name)
            && jiff::Timestamp::from_millisecond(self.at).is_ok()
            && self.focused < self.windows.len()
            && self.windows.len() <= MAX_WINDOWS
            && self.tab_count() <= MAX_TABS
            && self.windows.iter().all(|w| {
                w.frame.is_none_or(valid_frame) && w.restored_frame.is_none_or(valid_frame)
            })
    }

    pub fn capture(
        app: &crate::coordinator::AppCoordinator,
        profile: &ProfileId,
        name: &str,
        at: i64,
    ) -> Result<Self, &'static str> {
        let browser = &app.shown_state();
        let name = name.trim();
        if !valid_name(name) {
            return Err(t("Enter a workbench name of 1 to 80 characters."));
        }
        let owner = browser
            .profiles
            .get(profile)
            .and_then(|p| archive::key(profile, p.created_at).ok())
            .ok_or_else(|| t("This profile is unavailable."))?;
        let mut windows = Vec::new();
        let too_large = || {
            t(
                "This workbench is too large. Save up to 24 windows and 1,000 tabs, with at most 500 tabs per window.",
            )
        };
        let mut count = 0;
        for w in browser.saved_windows() {
            if w.kind != WindowKind::Main || &w.profile_id != profile {
                continue;
            }
            let Some(mut layout) = timeline::workbench_layout(browser, w) else {
                if w.tab_ids
                    .iter()
                    .filter_map(|id| browser.tabs.get(id))
                    .filter(|tab| {
                        &tab.profile_id == profile
                            && !tab.is_incognito()
                            && !tab.live.peek
                            && timeline::eligible(&tab.url)
                    })
                    .count()
                    > MAX_LAYOUT_TABS
                {
                    return Err(too_large());
                }
                continue;
            };
            count += layout.tabs.len();
            if windows.len() >= MAX_WINDOWS || count > MAX_TABS {
                return Err(too_large());
            }
            for group in &mut layout.groups {
                group.name.retain(|c| !c.is_control());
                group
                    .name
                    .truncate(group.name.floor_char_boundary(MAX_LAYOUT_NAME_BYTES));
            }
            windows.push(Window {
                frame: w.frame,
                maximized: w.maximized,
                restored_frame: if w.maximized { w.restored_frame } else { None },
                tab_layout: browser.tab_layout(w.id.as_str()),
                layout,
            });
        }
        if windows.is_empty() {
            return Err(t(
                "Open a regular web page in this profile before saving a workbench.",
            ));
        }
        let focused = browser
            .focus_order
            .iter()
            .find_map(|id| {
                windows
                    .iter()
                    .position(|w| w.layout.window.as_ref() == Some(id))
            })
            .unwrap_or(0);
        Ok(Self {
            version: SCHEMA,
            owner,
            name: name.to_owned(),
            at,
            focused,
            windows,
        })
    }

    pub fn restore(
        self,
        store: &BrowserStore,
        origin: &WindowId,
        active: &TabId,
        profile: &ProfileId,
    ) -> Result<(), ActionError> {
        store
            .dispatch_batch_with(|tx| {
                let browser = store.snapshot();
                let current = browser
                    .profiles
                    .get(profile)
                    .and_then(|p| archive::key(profile, p.created_at).ok());
                if !current.as_deref().is_some_and(|owner| self.valid(owner))
                    || !browser
                        .windows
                        .get(origin)
                        .is_some_and(|w| w.kind == WindowKind::Main && &w.profile_id == profile)
                    || !browser.active_tab(origin.as_str()).is_some_and(|tab| {
                        &tab.id == active && !tab.is_incognito() && tab.shows_new_tab()
                    })
                {
                    return Err(ActionError::Invalid(
                        "the workbench origin is no longer active",
                    ));
                }
                let mut front = None;
                for (index, mut w) in self.windows.into_iter().enumerate() {
                    w.layout.profile = Some(profile.clone());
                    let window =
                        timeline::add_window(tx, profile, w.restored_frame.or(w.frame), w.layout)?;
                    if w.maximized {
                        tx.run_batch_action(Action::SetWindowFrame {
                            window: window.clone(),
                            frame: w.frame,
                            maximized: true,
                            fitted: false,
                        })?;
                    }
                    tx.run_batch_action(Action::SetTabLayout {
                        window: Some(window.clone()),
                        layout: w.tab_layout,
                    })?;
                    if index == self.focused {
                        front = Some(window);
                    }
                }
                if let Some(window) = front {
                    tx.run_batch_action(Action::FocusWindow { window })?;
                }
                Ok(())
            })
            .map(|_| ())
    }
}
