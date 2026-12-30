use std::sync::Arc;

use serde_json::{Map, Value};
use yukon_state::settings::SettingsPatch;
use yukon_state::{Action, BrowserState, ProfileId};
use yukon_ui::fieldkit::{Panel, Request, Row};
use yukon_ui::i18n::t;

use crate::coordinator::AppCoordinator;
use crate::mouse_gestures::strokes::Direction::{Down, Left, Right, Up};
use crate::mouse_gestures::strokes::{ACTIONS, Direction, GestureAction};

#[cfg(test)]
mod tests;

const KEY: &str = "yukonGestureBindingsV1";

#[derive(Clone, Copy)]
struct Shape {
    key: &'static str,
    arrows: &'static str,
    path: &'static [Direction],
}

const fn shape(key: &'static str, arrows: &'static str, path: &'static [Direction]) -> Shape {
    Shape { key, arrows, path }
}

const SHAPES: [Shape; 16] = [
    shape("l", "←", &[Left]),
    shape("r", "→", &[Right]),
    shape("u", "↑", &[Up]),
    shape("d", "↓", &[Down]),
    shape("ud", "↑ ↓", &[Up, Down]),
    shape("dr", "↓ →", &[Down, Right]),
    shape("lu", "← ↑", &[Left, Up]),
    shape("ru", "→ ↑", &[Right, Up]),
    shape("ul", "↑ ←", &[Up, Left]),
    shape("ur", "↑ →", &[Up, Right]),
    shape("ld", "← ↓", &[Left, Down]),
    shape("rd", "→ ↓", &[Right, Down]),
    shape("dl", "↓ ←", &[Down, Left]),
    shape("du", "↓ ↑", &[Down, Up]),
    shape("lr", "← →", &[Left, Right]),
    shape("rl", "→ ←", &[Right, Left]),
];

fn standard(shape: Shape) -> Option<&'static GestureAction> {
    ACTIONS
        .iter()
        .find(|(path, _)| *path == shape.path)
        .map(|(_, action)| action)
}

fn allowed(name: &str) -> Option<&'static GestureAction> {
    ACTIONS
        .iter()
        .find(|(_, action)| action.command == name)
        .map(|(_, action)| action)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bindings([Option<&'static GestureAction>; SHAPES.len()]);

impl Default for Bindings {
    fn default() -> Self {
        Self(SHAPES.map(standard))
    }
}

impl Bindings {
    pub(crate) fn action(&self, directions: &[Direction]) -> Option<GestureAction> {
        let index = SHAPES.iter().position(|shape| shape.path == directions)?;
        self.0[index].copied()
    }
}

fn key(state: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() {
        return None;
    }
    Some(format!(
        "{}:{profile}",
        state.profiles.get(profile)?.created_at
    ))
}

pub(crate) fn bindings(state: &BrowserState, profile: &ProfileId) -> Bindings {
    let Some(entries) = state.persisted.extra.get(KEY).and_then(Value::as_object) else {
        return Bindings::default();
    };
    let Some(entry) = key(state, profile).and_then(|owner| entries.get(&owner)) else {
        return Bindings::default();
    };
    let Some(overrides) = entry.as_object() else {
        return Bindings([None; SHAPES.len()]);
    };
    Bindings(SHAPES.map(|shape| match overrides.get(shape.key) {
        Some(value) => value.as_str().and_then(allowed),
        None => standard(shape),
    }))
}

fn write(state: &BrowserState, profile: &ProfileId, action: &str) -> Option<BrowserState> {
    let current = key(state, profile)?;
    let mut next = state.clone();
    let extra = &mut Arc::make_mut(&mut next.persisted).extra;
    let entries = extra
        .entry(KEY)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()?;
    if action == "reset:confirm" {
        entries.remove(&current);
    } else {
        let (id, name) = action.strip_prefix("set:")?.split_once(':')?;
        let shape = SHAPES.into_iter().find(|s| s.key == id)?;
        let assignment = if name == "none" {
            None
        } else {
            Some(allowed(name)?)
        };
        let overrides = entries
            .entry(current.clone())
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()?;
        if standard(shape) == assignment {
            overrides.remove(id);
        } else {
            overrides.insert(id.to_owned(), Value::from(name));
        }
        if overrides.is_empty() {
            entries.remove(&current);
        }
    }
    entries.retain(|owner, _| {
        state
            .profiles
            .keys()
            .any(|id| key(state, id).as_ref() == Some(owner))
    });
    if entries.is_empty() {
        extra.remove(KEY);
    }
    Some(next)
}

fn label(action: Option<GestureAction>) -> &'static str {
    action.map_or_else(|| t("No action"), |a| t(a.title))
}

fn picker(choice: &Bindings, shape: Shape) -> Panel {
    let selected = choice.action(shape.path);
    let mut panel = Panel::new(t("Choose an action for this gesture."));
    panel.rows.push(
        Row::new(shape.arrows, label(selected))
            .section()
            .button(t("Back"), ""),
    );
    for action in ACTIONS
        .iter()
        .map(|(_, action)| Some(*action))
        .chain([None])
    {
        let row = if selected == action {
            Row::new(label(action), t("Selected"))
        } else {
            let name = action.map_or("none", |a| a.command);
            Row::new(label(action), "").button(t("Select"), format!("set:{}:{name}", shape.key))
        };
        panel.rows.push(row);
    }
    panel
}

fn panel(state: &BrowserState, profile: &ProfileId, action: &str) -> Option<Panel> {
    let choice = bindings(state, profile);
    if let Some(id) = action.strip_prefix("edit:") {
        return Some(picker(&choice, SHAPES.into_iter().find(|s| s.key == id)?));
    }
    if action == "reset" {
        let mut panel = Panel::new(format!(
            "{} {}",
            t("Reset gestures for this profile?"),
            t("Restore the eight default gestures. Other gestures will have no action.")
        ));
        panel.rows.push(
            Row::new(t("Gesture assignments"), "")
                .button(t("Reset"), "reset:confirm")
                .button(t("Cancel"), ""),
        );
        return Some(panel);
    }
    let mut panel = Panel::new(format!(
        "{} {}",
        t("Hold the right mouse button and draw on a page."),
        t("The switch applies to all profiles. Assignments stay in this profile.")
    ));
    let enabled = state.settings.mouse_gestures;
    let (status, button, toggle) = if enabled {
        (t("Enabled"), t("Turn off"), "off")
    } else {
        (t("Disabled"), t("Turn on"), "on")
    };
    panel.rows.push(
        Row::new(status, t("All profiles"))
            .section()
            .button(button, toggle),
    );
    if choice != Bindings::default() {
        panel
            .rows
            .push(Row::new(t("Gesture assignments"), "").button(t("Reset"), "reset"));
    }
    for shape in SHAPES {
        let current = choice.action(shape.path);
        panel.rows.push(
            Row::new(shape.arrows, label(current))
                .button(t("Change"), format!("edit:{}", shape.key)),
        );
    }
    Some(panel)
}

fn handle(app: &AppCoordinator, request: &Request) -> Option<Panel> {
    let origin = &request.origin;
    let action = request.action.as_str();
    let valid = |state: &BrowserState| {
        app.fieldkit.generation() == request.generation
            && super::valid(state, origin)
            && state.tabs[&origin.tab].page.nav_seq == request.navigation
            && !AppCoordinator::private_tab_locked_in(state, &origin.tab)
            && !app.curtain_active()
    };
    match action {
        "" | "reset" => {}
        "on" | "off" => {
            app.dispatch_quietly_if(
                Action::UpdateSettings {
                    patch: SettingsPatch::new().set("mouseGestures", action == "on"),
                    from_sync: false,
                },
                valid,
            )?;
        }
        _ if action.starts_with("edit:") => {}
        _ => {
            app.store().edit(|state| {
                if !valid(state) {
                    return None;
                }
                Some((write(state, &origin.profile, action)?, ()))
            })?;
            app.store().flush_soon();
            app.mark_dirty();
        }
    }
    let state = app.store().snapshot();
    if !valid(&state) {
        return None;
    }
    panel(&state, &origin.profile, action)
}

pub(super) fn run(app: &AppCoordinator, request: &Request) -> Panel {
    handle(app, request).unwrap_or_else(|| Panel::new(t("Reopen this tool from the compass.")))
}
