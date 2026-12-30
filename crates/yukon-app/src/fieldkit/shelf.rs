use std::collections::HashMap;
use std::sync::Arc;

use super::{Origin, Panel, Row, Tool, safe_url, valid};
use crate::coordinator::AppCoordinator;
use yukon_state::tabs::SecurityState;
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserState, ProfileId, WindowId};
use yukon_ui::fieldkit::{ShelfAction, ShelfSnapshot, ShelfValue};
use yukon_ui::i18n::{t, tf};
use yukon_ui::primitives::file_drag::plain_path;

#[cfg(test)]
mod tests;

const TOTAL_BYTES: usize = 32 * 1024 * 1024;

#[derive(Default)]
pub(super) struct State {
    shelves: HashMap<ProfileId, ShelfSnapshot>,
    serial: u64,
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.shelves.retain(|p, _| !remove(p));
}

fn available(state: &BrowserState, origin: &Origin) -> bool {
    !origin.profile.is_incognito()
        && state.profiles.contains_key(&origin.profile)
        && state.window(origin.window.as_str()).is_some_and(|window| {
            window.kind == WindowKind::Main && window.profile_id == origin.profile
        })
        && state.active_tab(origin.window.as_str()).is_some_and(|tab| {
            tab.id == origin.tab
                && tab.window_id == origin.window
                && tab.profile_id == origin.profile
                && !tab.is_incognito()
                && !tab.live.peek
                && tab.live.security != SecurityState::Dangerous
                && safe_url(&tab.url)
        })
}

fn size(item: &ShelfValue) -> Option<usize> {
    match item {
        ShelfValue::Link(url) => safe_url(url).then_some(url.len()),
        ShelfValue::Text(text) => (text.len() <= ShelfSnapshot::TEXT_BYTES
            && !text.trim().is_empty()
            && !text.contains('\0'))
        .then_some(text.len()),
        ShelfValue::File(path, _) => {
            let path_str = path.to_str()?;
            (path_str.len() <= 8192 && !path_str.chars().any(char::is_control) && plain_path(path))
                .then_some(path_str.len())
        }
        ShelfValue::Image(image) => {
            let bytes = image.bytes.len();
            (bytes <= ShelfSnapshot::IMAGE_BYTES
                && image::guess_format(&image.bytes).is_ok_and(|format| {
                    format.to_mime_type() == image.format.mime_type()
                        && matches!(
                            image.format,
                            gpui::ImageFormat::Png
                                | gpui::ImageFormat::Jpeg
                                | gpui::ImageFormat::Gif
                                | gpui::ImageFormat::Webp
                                | gpui::ImageFormat::Tiff
                        )
                }))
            .then_some(bytes)
        }
    }
}

fn next(serial: &mut u64) -> u64 {
    *serial = serial.wrapping_add(1).max(1);
    *serial
}

fn add(shelf: &mut ShelfSnapshot, serial: &mut u64, items: Vec<ShelfValue>) {
    if items.is_empty() || items.len() > ShelfSnapshot::LIMIT {
        shelf.message = Some(t("Drop up to 24 links, images, text snippets or files."));
        return;
    }
    let Some(incoming) = items.iter().map(size).sum::<Option<usize>>() else {
        shelf.message = Some(t(
            "Use web links, text up to 64 KiB, images up to 8 MiB or regular files.",
        ));
        return;
    };
    let used: usize = shelf.items.iter().filter_map(|(_, item)| size(item)).sum();
    if shelf.items.len() + items.len() > ShelfSnapshot::LIMIT || used + incoming > TOTAL_BYTES {
        shelf.message = Some(t(
            "Shelf full. Remove items to stay under 24 items and 32 MiB.",
        ));
        return;
    }
    for value in items.into_iter().rev() {
        shelf.items.insert(0, (next(serial), Arc::new(value)));
    }
    shelf.folded = false;
}

fn reset(shelf: &mut ShelfSnapshot, serial: &mut u64, visible: bool, clear: bool) {
    shelf.session = next(serial);
    shelf.visible = visible;
    shelf.folded = false;
    shelf.message = None;
    if clear {
        shelf.items.clear();
    }
}

impl State {
    fn apply(&mut self, profile: &ProfileId, action: ShelfAction) -> bool {
        let Some(shelf) = self.shelves.get_mut(profile).filter(|s| s.visible) else {
            return false;
        };
        let session = shelf.session;
        match action {
            ShelfAction::Add(s, items) if s == session => {
                shelf.message = None;
                add(shelf, &mut self.serial, items);
            }
            ShelfAction::Remove(s, id) if s == session => {
                shelf.items.retain(|(key, _)| *key != id);
                shelf.message = None;
            }
            ShelfAction::Fold(s) if s == session => shelf.folded = !shelf.folded,
            ShelfAction::Hide(s) if s == session => reset(shelf, &mut self.serial, false, false),
            ShelfAction::Clear(s) if s == session => reset(shelf, &mut self.serial, true, true),
            ShelfAction::Message(s, message) if s == session => shelf.message = Some(message),
            _ => return false,
        }
        true
    }

    fn home(&mut self, profile: &ProfileId, action: &str) -> (Panel, bool) {
        let shelf = self.shelves.entry(profile.clone()).or_default();
        let before = shelf.session;
        if let Some((verb, token)) = action.split_once(':')
            && token.parse::<u64>() == Ok(before)
        {
            match verb {
                "show" => reset(shelf, &mut self.serial, true, false),
                "hide" => reset(shelf, &mut self.serial, false, false),
                "clear" => reset(shelf, &mut self.serial, shelf.visible, true),
                _ => {}
            }
        }
        let mut panel = Panel::new(t(
            "Drag links, images, text or files onto the shelf. Switch sites and drag an item off the shelf to use it.",
        ));
        let mut row = Row::new(
            tf(
                "{count} of 24 spots used",
                &[("count", &shelf.items.len().to_string())],
            ),
            t(
                "Only in this profile until you quit. Hiding keeps the items. Clearing leaves the original files untouched.",
            ),
        );
        row = if shelf.visible {
            row.button(t("Hide shelf"), format!("hide:{}", shelf.session))
        } else {
            row.button(
                t("Show shelf on websites"),
                format!("show:{}", shelf.session),
            )
        };
        if !shelf.items.is_empty() {
            row = row.button(t("Clear shelf"), format!("clear:{}", shelf.session));
        }
        panel.rows.push(row);
        (panel, before != shelf.session)
    }
}

fn repaint(app: &AppCoordinator, profile: &ProfileId) {
    for window in app.shown_state().windows.values() {
        if window.kind == WindowKind::Main && &window.profile_id == profile {
            app.touch(window.id.clone());
        }
    }
    app.wake();
}

impl AppCoordinator {
    pub(crate) fn shelf_action(&self, origin: &Origin, action: ShelfAction) -> ShelfSnapshot {
        let mut state = self.fieldkit.shelf.lock();
        if !state
            .shelves
            .get(&origin.profile)
            .is_some_and(|s| s.visible)
        {
            return ShelfSnapshot::default();
        }
        let browser = self.shown_state();
        if !available(&browser, origin) {
            return ShelfSnapshot::default();
        }
        if matches!(action, ShelfAction::Inspect) {
            return state.shelves[&origin.profile].clone();
        }
        let changed = state.apply(&origin.profile, action);
        drop(state);
        if changed {
            repaint(self, &origin.profile);
        }
        ShelfSnapshot::default()
    }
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
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return Panel::default();
    };
    if !valid(
        &browser,
        &Origin {
            window: window.clone(),
            profile: profile.clone(),
            tab: tab.id.clone(),
        },
    ) {
        return Panel::default();
    }
    let (panel, changed) = app.fieldkit.shelf.lock().home(profile, action);
    if changed {
        repaint(app, profile);
    }
    panel
}
