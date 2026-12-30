use super::*;
use yukon_state::omnibox::url::host_of;

pub(super) fn render(
    state: &BrowserState,
    mixer: &State,
    window: &WindowId,
    channels: Vec<Channel<'_>>,
    stale: bool,
) -> Panel {
    let solo = mixer.solo.get(window);
    let mut panel = Panel::new(if stale {
        t("That tab changed. Choose a tab again.")
    } else if solo.is_some() {
        t("Other tabs in this window are quiet. Their levels are preserved.")
    } else {
        t("Set the volume of media in this window. Levels last until you close the tabs.")
    });
    for channel in channels {
        let tab = channel.tab;
        let key = channel.key;
        let selected = solo.is_some_and(|s| s.document == key);
        let fader = mixer.levels.get(&tab.id);
        let value = match fader {
            Some(f) if f.level == 0 || f.track != channel.media.track => f.level,
            _ => channel
                .media
                .level
                .or_else(|| fader.map(|f| f.level))
                .unwrap_or(100),
        };
        let mute_only = channel.mute_only(mixer);
        let status = if yukon_state::mute::silenced(state, tab) {
            t("Muted in tab or site settings")
        } else if solo.is_some() && !selected {
            t("Temporarily muted")
        } else if mute_only {
            t("This source only supports mute and unmute.")
        } else if value == 0 {
            t("Muted")
        } else {
            match channel.media.playback {
                Playback::Playing => t("Playing"),
                Playback::Paused => t("Paused"),
                Playback::None => t("When media starts"),
            }
        };
        let host: String = host_of(&tab.url).chars().take(64).collect();
        let name: String = tab.own_title().chars().take(96).collect();
        let row = if name.is_empty() {
            Row::new(
                if host.is_empty() {
                    t("Untitled").to_owned()
                } else {
                    host
                },
                status,
            )
        } else if host.is_empty() || host == name {
            Row::new(name, status)
        } else {
            Row::new(name, format!("{host} · {status}"))
        };
        let row = if selected {
            row.section()
                .button(t("Restore previous mix"), format!("restore:{key}"))
        } else {
            row.button(t("Listen only to this tab"), format!("solo:{key}"))
        };
        panel.rows.push(if mute_only {
            if value == 0 {
                row.button(t("Unmute"), format!("level:{key}:100"))
            } else {
                row.button(t("Mute"), format!("level:{key}:0"))
            }
        } else {
            row.volume(value, format!("level:{key}:"))
        });
    }
    panel
}
