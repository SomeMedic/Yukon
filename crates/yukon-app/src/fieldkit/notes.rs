use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use yukon_state::tabs::Tab;
use yukon_state::windows::{ToastKind, WindowKind};
use yukon_state::{Action, BrowserState, ProfileId, WindowId};
use yukon_ui::fieldkit::Editor;
use yukon_ui::i18n::t;

use super::{Panel, Row, Tool, safe_url, timeline};
use crate::coordinator::AppCoordinator;
use archive::Book;
pub(super) use reminders::{State, clear, observe};

mod archive;
mod panel;
mod reminders;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    revision: Uuid,
    site: String,
    page: Option<String>,
    label: String,
    text: String,
}

struct Page {
    key: String,
    label: String,
    site: String,
    page: String,
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn owner(browser: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() || profile.as_str().is_empty() {
        return None;
    }
    let created = browser.profiles.get(profile)?.created_at;
    Some(digest(&format!("{created}/{profile}")))
}

fn page_for(tab: &Tab, window: &WindowId, profile: &ProfileId) -> Option<Page> {
    if tab.window_id != *window
        || tab.profile_id != *profile
        || tab.is_incognito()
        || tab.live.peek
        || tab.live.account.is_some()
        || !tab.page.has_page()
        || !safe_url(&tab.url)
        || !timeline::eligible(tab.url.split('#').next()?)
    {
        return None;
    }
    let url = url::Url::parse(&tab.url).ok()?;
    let site = url.origin().ascii_serialization();
    let page = digest(url.as_str());
    let key = digest(&format!("{}:{page}:{}", tab.page.nav_seq, tab.id));
    let label = if tab.title.trim().is_empty()
        || tab.title.contains("://")
        || tab.title.contains(['?', '#'])
    {
        format!("{}{}", url.host_str()?, url.path())
    } else {
        tab.title.trim().to_owned()
    };
    Some(Page {
        key,
        label: label
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect(),
        site,
        page,
    })
}

fn sources(state: &BrowserState, window: &WindowId, profile: &ProfileId) -> Vec<Page> {
    let Some(active) = state.active_tab(window.as_str()) else {
        return Vec::new();
    };
    let mut tabs = state.view_tabs(window.as_str(), Some(profile));
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let mut seen = HashSet::new();
    tabs.into_iter()
        .filter_map(|tab| page_for(tab, window, profile))
        .filter(|item| seen.insert(item.page.clone()))
        .map(|mut item| {
            item.key = digest(&format!(
                "{}:{}:{}",
                active.id, active.page.nav_seq, item.key
            ));
            item
        })
        .collect()
}

fn draft(action: &str, pages: &[Page]) -> Option<Note> {
    let (kind, key) = action.split_once(':')?;
    let page = pages.iter().find(|item| item.key == key)?;
    let scope = match kind {
        "page" => Some(page.page.clone()),
        "site" => None,
        _ => return None,
    };
    Some(Note {
        revision: Uuid::new_v4(),
        site: page.site.clone(),
        page: scope,
        label: if kind == "page" {
            page.label.clone()
        } else {
            String::new()
        },
        text: String::new(),
    })
}

impl Note {
    fn matches(&self, page: &Page) -> bool {
        self.site == page.site && self.page.as_ref().is_none_or(|key| key == &page.page)
    }

    fn caption(&self) -> String {
        if self.page.is_some() {
            format!("{} · {}", t("This page"), self.label)
        } else {
            t("Entire site").to_owned()
        }
    }
}

fn failure(action: &str, message: &str) -> Panel {
    let mut panel = Panel::new(message);
    if action.starts_with("page:") || action.starts_with("site:") || action.starts_with("update:") {
        panel.editor = Some(Editor {
            text: String::new(),
            save: action.to_owned(),
        });
    } else {
        panel
            .rows
            .push(Row::new("", "").button(t("Back to notes"), ""));
    }
    panel
}

pub(super) fn summaries(
    root: &std::path::Path,
    state: &BrowserState,
    profile: &ProfileId,
) -> std::io::Result<Vec<super::spatial::Saved>> {
    let key = owner(state, profile).ok_or(std::io::ErrorKind::PermissionDenied)?;
    Ok(Book::read(root, key)?
        .notes
        .into_iter()
        .map(|note| super::spatial::Saved {
            title: note.text,
            site: note.site,
            reference: super::spatial::Reference::Note(note.revision),
        })
        .collect())
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _tool: Tool,
    action: &str,
    input: &str,
) -> Panel {
    let unavailable = t("Could not access your notes. Your files were left unchanged.");
    let browser = app.shown_state();
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return failure(action, unavailable);
    };
    let navigation = tab.page.nav_seq;
    let origin = super::Origin {
        window: window.clone(),
        profile: profile.clone(),
        tab: tab.id.clone(),
    };
    if !super::valid(&browser, &origin) {
        return failure(action, unavailable);
    }
    let (Some(key), Some(root)) = (owner(&browser, profile), app.config.data_dir.clone()) else {
        return failure(action, unavailable);
    };
    let slot = app.fieldkit.notes.lock().slot(profile, &key);
    let window = window.clone();
    let profile = profile.clone();
    let weak = app.weak();
    let generation = app.fieldkit.generation();
    let command = action.to_owned();
    let input = input.to_owned();
    let locale = yukon_ui::i18n::active();
    let result =
        crate::counted::prepare_in_background(app.background_executor.get(), "notes", move || {
            let mut index = slot.lock();
            let mut book = Book::read(&root, key.clone()).map_err(|_| unavailable)?;
            let app = weak.upgrade().ok_or(unavailable)?;
            let browser = app.shown_state();
            if app.fieldkit.generation() != generation
                || owner(&browser, &profile).as_ref() != Some(&key)
                || !super::valid(&browser, &origin)
                || browser.tabs[&origin.tab].page.nav_seq != navigation
            {
                return Err(unavailable);
            }
            let pages = sources(&browser, &window, &profile);
            yukon_ui::i18n::with_locale(locale, || {
                let action = command.as_str();
                let panel = if ["site:", "page:", "update:", "remove:"]
                    .iter()
                    .any(|prefix| action.starts_with(prefix))
                {
                    let message = book.change(action, &input, &pages)?;
                    book.write(&root).map_err(|_| unavailable)?;
                    let mut panel = panel::list(&book, &pages, "", "");
                    panel.message = message.to_owned();
                    panel
                } else {
                    panel::show(&book, &pages, action, &input)?
                };
                *index = Some(reminders::Index::new(&book));
                Ok(panel)
            })
        })
        .await;
    result
        .unwrap_or(Err(unavailable))
        .unwrap_or_else(|message| failure(action, message))
}
