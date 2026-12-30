use std::collections::{HashMap, hash_map::RandomState};
use std::hash::BuildHasher;

use super::{Panel, Row, Tool};
use crate::coordinator::AppCoordinator;
use yukon_state::tabs::Tab;
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;
use yukon_ui::media::session::{MediaAction, Playback, can_report_media, volume_level};

mod panel;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    tokens: RandomState,
    levels: HashMap<TabId, Fader>,
    solo: HashMap<WindowId, Solo>,
}

struct Fader {
    profile: ProfileId,
    owner: u64,
    level: u8,
    track: Option<u64>,
    mute_only: bool,
}

struct Solo {
    profile: ProfileId,
    tab: TabId,
    document: u64,
}

fn regular(state: &BrowserState, tab: &Tab) -> bool {
    !tab.is_incognito()
        && !tab.live.peek
        && !tab.shows_new_tab()
        && state.profiles.contains_key(&tab.profile_id)
        && state.window(tab.window_id.as_str()).is_some_and(|window| {
            window.kind == WindowKind::Main && window.profile_id == tab.profile_id
        })
}

fn owner(tokens: &RandomState, tab: &Tab) -> u64 {
    tokens.hash_one((
        &tab.id,
        &tab.profile_id,
        &tab.window_id,
        tab.live.window_generation,
        tab.profile_generation,
    ))
}

fn document(tokens: &RandomState, tab: &Tab) -> u64 {
    tokens.hash_one((
        owner(tokens, tab),
        &tab.url,
        tab.page.navigation_seq(),
        &tab.live.engine_tab_id,
        &tab.live.navigation,
    ))
}

pub(super) fn clear(mixer: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    mixer.levels.retain(|_, fader| !remove(&fader.profile));
    mixer.solo.retain(|_, solo| !remove(&solo.profile));
}

pub(super) fn observe(mixer: &mut State, state: &BrowserState) -> bool {
    let count = mixer.levels.len() + mixer.solo.len();
    mixer.levels.retain(|id, fader| {
        state
            .tab(id.as_str())
            .is_some_and(|tab| regular(state, tab) && fader.owner == owner(&mixer.tokens, tab))
    });
    mixer.solo.retain(|_, solo| {
        state
            .tab(solo.tab.as_str())
            .is_some_and(|tab| regular(state, tab) && solo.document == document(&mixer.tokens, tab))
    });
    count != mixer.levels.len() + mixer.solo.len()
}

#[derive(Default)]
struct Media {
    level: Option<u8>,
    playback: Playback,
    track: Option<u64>,
}

fn media(app: &AppCoordinator, tokens: &RandomState, tab: &Tab) -> Media {
    let bridge = app.bridge.lock();
    let Some(session) = bridge
        .media
        .book
        .session(&tab.id)
        .filter(|_| can_report_media(tab))
    else {
        return Media::default();
    };
    let now = &session.now;
    let level = now
        .volume
        .and_then(volume_level)
        .map(|v| (v * 100.).round() as u8);
    Media {
        level,
        playback: now.playback,
        track: level
            .map(|_| tokens.hash_one((document(tokens, tab), &now.title, &now.artist, &now.album))),
    }
}

impl AppCoordinator {
    pub(crate) fn mixer_silenced(&self, state: &BrowserState, tab: &Tab) -> bool {
        let mixer = self.fieldkit.mixer.lock();
        let zero = mixer
            .levels
            .get(&tab.id)
            .is_some_and(|fader| fader.level == 0 && fader.owner == owner(&mixer.tokens, tab));
        let excluded = mixer
            .solo
            .get(&tab.window_id)
            .is_some_and(|solo| solo.profile == tab.profile_id && solo.tab != tab.id);
        (zero || excluded) && regular(state, tab)
    }

    pub(crate) fn mixer_player_volume(&self, id: &TabId, level: f64) {
        let mut mixer = self.fieldkit.mixer.lock();
        if let Some(fader) = mixer.levels.get_mut(id) {
            let previous = fader.level;
            fader.level = (level * 100.).round() as u8;
            if (previous == 0) != (fader.level == 0) {
                drop(mixer);
                self.mark_dirty();
            }
        }
    }

    pub(crate) fn mixer_now_playing(&self, state: &BrowserState, id: &TabId) {
        let tokens = {
            let mixer = self.fieldkit.mixer.lock();
            if !mixer.levels.contains_key(id) {
                return;
            }
            mixer.tokens.clone()
        };
        let Some(tab) = state.tab(id.as_str()).filter(|tab| regular(state, tab)) else {
            return;
        };
        let current = media(self, &tokens, tab);
        let mut mixer = self.fieldkit.mixer.lock();
        let Some(fader) = mixer
            .levels
            .get_mut(id)
            .filter(|f| f.owner == owner(&tokens, tab))
        else {
            return;
        };
        if fader.track == current.track || current.level == Some(0) {
            return;
        }
        fader.track = current.track;
        if current.level.is_some() {
            fader.mute_only = false;
        }
        let level = fader.level;
        drop(mixer);
        if level > 0 && current.level.is_some_and(|value| value != level) {
            self.run_media_action(id.clone(), MediaAction::SetVolume(f64::from(level) / 100.));
        }
    }
}

struct Channel<'a> {
    tab: &'a Tab,
    key: u64,
    media: Media,
}

impl Channel<'_> {
    fn mute_only(&self, mixer: &State) -> bool {
        self.media.level.is_none()
            && (self.tab.live.audible
                || mixer.levels.get(&self.tab.id).is_some_and(|f| f.mute_only))
    }
}

enum Change {
    Native,
    Volume {
        id: TabId,
        level: u8,
        toggle_mute: bool,
    },
}

fn adjust(mixer: &mut State, channels: &[Channel<'_>], action: &str) -> Option<Change> {
    let mut parts = action.split(':');
    let command = parts.next()?;
    let key = parts.next()?.parse::<u64>().ok()?;
    let channel = channels.iter().find(|row| row.key == key)?;
    let tab = channel.tab;
    match (command, parts.next(), parts.next()) {
        ("solo", None, None) => {
            mixer.solo.insert(
                tab.window_id.clone(),
                Solo {
                    profile: tab.profile_id.clone(),
                    tab: tab.id.clone(),
                    document: key,
                },
            );
            Some(Change::Native)
        }
        ("restore", None, None)
            if mixer
                .solo
                .get(&tab.window_id)
                .is_some_and(|s| s.document == key) =>
        {
            mixer.solo.remove(&tab.window_id);
            Some(Change::Native)
        }
        ("level", Some(raw), None) => {
            let level = raw.parse::<u8>().ok().filter(|v| *v <= 100)?;
            let mute_only = channel.mute_only(mixer);
            if mute_only && level != 0 {
                if level != 100 {
                    return None;
                }
                mixer.levels.remove(&tab.id);
                return Some(Change::Native);
            }
            let previous = mixer.levels.insert(
                tab.id.clone(),
                Fader {
                    profile: tab.profile_id.clone(),
                    owner: owner(&mixer.tokens, tab),
                    level,
                    track: channel.media.track,
                    mute_only,
                },
            );
            Some(Change::Volume {
                id: tab.id.clone(),
                level,
                toggle_mute: (level == 0) != previous.is_some_and(|f| f.level == 0),
            })
        }
        _ => None,
    }
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    _: Tool,
    action: &str,
    _: &str,
) -> Panel {
    let state = app.shown_state();
    let tokens = app.fieldkit.mixer.lock().tokens.clone();
    let mut channels = state
        .view_tabs(window.as_str(), Some(profile))
        .into_iter()
        .filter(|tab| {
            tab.window_id == *window && tab.profile_id == *profile && regular(&state, tab)
        })
        .map(|tab| Channel {
            tab,
            key: document(&tokens, tab),
            media: media(app, &tokens, tab),
        })
        .collect::<Vec<_>>();
    channels.sort_by_key(|row| match row.media.playback {
        Playback::Playing => 0,
        Playback::Paused => 1,
        Playback::None => 2,
    });
    if channels.is_empty() {
        return Panel::new(t("Open a regular tab in this window to mix its sound."));
    }
    let mut mixer = app.fieldkit.mixer.lock();
    let mut stale = false;
    if !action.is_empty() {
        let change = adjust(&mut mixer, &channels, action);
        drop(mixer);
        match change {
            Some(Change::Volume {
                id,
                level,
                toggle_mute,
            }) => {
                if let Some(row) = channels.iter_mut().find(|row| row.tab.id == id)
                    && row.media.level.is_some()
                    && level > 0
                {
                    app.run_media_action(id, MediaAction::SetVolume(f64::from(level) / 100.));
                    row.media.level = Some(level);
                }
                if toggle_mute {
                    app.mark_dirty();
                }
            }
            Some(Change::Native) => app.mark_dirty(),
            None => stale = true,
        }
        mixer = app.fieldkit.mixer.lock();
    }
    panel::render(&state, &mixer, window, channels, stale)
}
