use std::sync::Arc;

use serde_json::{Map, Value};
use yukon_state::{BrowserState, ProfileId};
use yukon_ui::fieldkit::{Atmosphere, Panel, Request, Row, Tool, Weather};
use yukon_ui::i18n::t;

use crate::coordinator::AppCoordinator;

const KEY: &str = "yukonAtmosphereV1";

fn key(state: &BrowserState, profile: &ProfileId) -> Option<String> {
    if profile.is_incognito() {
        return None;
    }
    Some(format!(
        "{}:{profile}",
        state.profiles.get(profile)?.created_at
    ))
}

fn read(state: &BrowserState, profile: &ProfileId) -> Option<Atmosphere> {
    let entries = state.persisted.extra.get(KEY)?.as_object()?;
    serde_json::from_value(entries.get(&key(state, profile)?)?.clone()).ok()
}

fn write(state: &BrowserState, profile: &ProfileId, choice: Atmosphere) -> Option<BrowserState> {
    let current = key(state, profile)?;
    let mut next = state.clone();
    let extra = &mut Arc::make_mut(&mut next.persisted).extra;
    let entries = extra
        .entry(KEY)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()?;
    entries.retain(|entry, _| {
        state
            .profiles
            .keys()
            .any(|id| key(state, id).as_ref() == Some(entry))
    });
    if choice == Atmosphere::default() {
        entries.remove(&current);
        if entries.is_empty() {
            extra.remove(KEY);
        }
    } else {
        entries.insert(current, serde_json::to_value(choice).ok()?);
    }
    Some(next)
}

impl AppCoordinator {
    pub(crate) fn atmosphere(&self, profile: &ProfileId) -> Atmosphere {
        read(&self.store().snapshot(), profile).unwrap_or_default()
    }
}

fn apply(mut choice: Atmosphere, tool: Tool, action: &str) -> Option<Atmosphere> {
    match (tool, action) {
        (Tool::Landscapes, "on" | "off") => choice.dynamic = action == "on",
        (Tool::Ambient, "on" | "off") => choice.ambient = action == "on",
        (Tool::Wheel, "on" | "off") => choice.wheel = action == "on",
        (Tool::Weather, value) => {
            choice.weather = match value {
                "off" => Weather::Off,
                "rain" => Weather::Rain,
                "snow" => Weather::Snow,
                "fog" => Weather::Fog,
                "clouds" => Weather::Clouds,
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(choice)
}

fn toggle(title: &str, enabled: bool) -> Row {
    if enabled {
        Row::new(title, t("Enabled")).button(t("Turn off"), "off")
    } else {
        Row::new(title, t("Disabled")).button(t("Turn on"), "on")
    }
}

fn panel(tool: Tool, choice: Atmosphere) -> Panel {
    let (message, rows) = match tool {
        Tool::Landscapes => (
            t(
                "Follow local time on the built-in new tab backgrounds. Your own wallpaper takes priority.",
            ),
            vec![
                toggle(t("Dynamic landscapes"), choice.dynamic),
                Row::new(t("Daylight"), t("Dawn · Morning · Day")),
                Row::new(t("After sunset"), t("Sunset · Night · Northern lights")),
            ],
        ),
        Tool::Weather => (
            t("Choose a local effect for new tabs. No location or forecast is requested."),
            [
                (Weather::Off, t("No weather"), "off"),
                (Weather::Rain, t("Rain"), "rain"),
                (Weather::Snow, t("Snow"), "snow"),
                (Weather::Fog, t("Fog"), "fog"),
                (Weather::Clouds, t("Clouds"), "clouds"),
            ]
            .into_iter()
            .map(|(value, title, action)| {
                if value == choice.weather {
                    Row::new(title, t("Selected"))
                } else {
                    Row::new(title, "").button(t("Apply"), action)
                }
            })
            .collect(),
        ),
        Tool::Ambient => (
            t(
                "Tint the window edges with colors from the active page or video. Colors stay on this device.",
            ),
            vec![
                toggle(t("Ambient light"), choice.ambient),
                Row::new(
                    t("Reduce Motion"),
                    t("When enabled, Yukon uses a still tint."),
                ),
            ],
        ),
        Tool::Wheel => (
            t("Open the wheel near the pointer. Choose an action or press Esc to dismiss."),
            vec![
                Row::new(t("Command wheel"), t("Quick actions at the pointer"))
                    .button(t("Open menu"), "wheel:open"),
                toggle(
                    &yukon_state::platform_copy::command_wheel_label(),
                    choice.wheel,
                ),
            ],
        ),
        _ => return Panel::default(),
    };
    Panel {
        rows,
        ..Panel::new(message)
    }
}

pub(super) fn run(app: &AppCoordinator, request: &Request) -> Panel {
    let tool = request.tool;
    let origin = &request.origin;
    if request.action.is_empty() {
        return panel(tool, app.atmosphere(&origin.profile));
    }
    let choice = app.store().edit(|state| {
        if app.fieldkit.generation() != request.generation
            || !super::valid(state, origin)
            || state.tabs[&origin.tab].page.nav_seq != request.navigation
            || AppCoordinator::private_tab_locked_in(state, &origin.tab)
            || app.curtain_active()
        {
            return None;
        }
        let choice = apply(
            read(state, &origin.profile).unwrap_or_default(),
            tool,
            &request.action,
        )?;
        Some((write(state, &origin.profile, choice)?, choice))
    });
    let Some(choice) = choice else {
        return Panel::new(t("Reopen this tool from the compass."));
    };
    app.store().flush_soon();
    for window in app
        .shown_state()
        .windows
        .values()
        .filter(|w| w.profile_id == origin.profile)
    {
        app.touch(window.id.clone());
    }
    app.mark_dirty();
    panel(tool, choice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::persistence::session::{LoadOptions, SessionData};

    #[test]
    fn effects_are_independent_explicit_and_opt_in() {
        let mut settings = Atmosphere::default();
        for (tool, action) in [
            (Tool::Landscapes, "on"),
            (Tool::Ambient, "on"),
            (Tool::Wheel, "on"),
            (Tool::Weather, "snow"),
        ] {
            settings = apply(settings, tool, action).unwrap();
            assert_eq!(apply(settings, tool, action), Some(settings));
            assert_eq!(apply(settings, tool, "invalid"), None);
        }
        assert_eq!(
            settings,
            Atmosphere {
                dynamic: true,
                weather: Weather::Snow,
                ambient: true,
                wheel: true
            }
        );
        assert_eq!(apply(settings, Tool::Weather, "on"), None);
        assert_eq!(apply(settings, Tool::Wheel, "rain"), None);
        assert_eq!(apply(settings, Tool::Lock, "off"), None);
        for effect in ["off", "fog", "snow", "rain", "clouds"] {
            let changed = apply(settings, Tool::Weather, effect).unwrap();
            let rows = panel(Tool::Weather, changed).rows;
            assert_eq!(rows.len(), 5);
            assert_eq!(rows.iter().filter(|r| r.buttons.is_empty()).count(), 1);
            assert!(changed.dynamic && changed.ambient && changed.wheel);
        }
    }

    #[test]
    fn effects_survive_session_roundtrip_and_ignore_missing_or_damaged_records() {
        let state = BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0);
        let id = ProfileId::default_profile();
        let choice = Atmosphere {
            dynamic: true,
            weather: Weather::Fog,
            ..Default::default()
        };
        let next = write(&state, &id, choice).unwrap();
        assert_eq!(read(&state, &id), None);
        let (data, _) = yukon_state::persistence::session::session_from_doc(
            serde_json::from_str(&next.session_json()).unwrap(),
            LoadOptions::default(),
        );
        let mut loaded = BrowserState::from_session(data, 42);
        assert_eq!(read(&loaded, &id), Some(choice));
        assert_eq!(read(&loaded, &ProfileId::new("other")), None);
        let clean = write(&loaded, &id, Atmosphere::default()).unwrap();
        assert!(!clean.persisted.extra.contains_key(KEY));
        let key = key(&loaded, &id).unwrap();
        Arc::make_mut(&mut loaded.persisted)
            .extra
            .get_mut(KEY)
            .unwrap()[key] = serde_json::json!({"ambient":true,"weather":"bad"});
        assert_eq!(read(&loaded, &id), None);
    }
}
