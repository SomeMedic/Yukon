use super::{Anchor, Placement, TourStop};
use yukon_state::shortcuts::{Platform, key_text};
use yukon_theme::tokens::radius;

pub fn sidebar_body(keys: Option<&str>) -> String {
    match keys {
        Some(keys) => crate::i18n::tf("{keys} hides the sidebar. Move the pointer to the window's left edge to peek at your tabs while it's hidden.", &[("keys", keys)]),
        None => "Hide Tabs hides the sidebar. Move the pointer to the window's left edge to peek at your tabs while it's hidden.".to_owned(),
    }
}

pub(super) const LINUX_DONE: &str = "Everything else is in the menu button's menus and in Settings (Ctrl+,). You can take this tour again from the Help menu.";

const DESKTOP_SPLIT: &str = "Drag a tab onto the page to split the window, or press ⌘\\. ⌃⇧] and ⌃⇧[ move between the panes.";

pub fn stops(sidebar_keys: Option<&str>, platform: Platform) -> Vec<TourStop> {
    mac_stops(sidebar_keys)
        .into_iter()
        .map(|mut stop| {
            stop.title = crate::i18n::t(stop.title);
            stop.body = match stop.id {
                "done" if platform == Platform::Linux => crate::i18n::t(LINUX_DONE).to_owned(),
                "split" if !platform.is_mac() => {
                    key_text(crate::i18n::t(DESKTOP_SPLIT), platform).into_owned()
                }
                _ => key_text(crate::i18n::tr(&stop.body), platform).into_owned(),
            };
            stop
        })
        .collect()
}

fn mac_stops(sidebar_keys: Option<&str>) -> Vec<TourStop> {
    vec![
        TourStop {
            id: "commandBar",
            title: "Search or go anywhere",
            body: "Type a question, an address or the name of an open tab. ⌘L brings the command bar up from any page, and ⌘T opens a new tab.".to_owned(),
            anchor: Some(Anchor::CommandBar),
            placement: Placement::Below,
            radius: 20.0,
            pad: 6.0,
        },
        TourStop {
            id: "tabs",
            title: "Your tabs live in the sidebar",
            body: "New tabs land here. Drag them to reorder or group them; right-click one to pin it, so it's always a click away.".to_owned(),
            anchor: Some(Anchor::Tabs),
            placement: Placement::BesideSidebar,
            radius: 10.0,
            pad: 4.0,
        },
        TourStop {
            id: "sidebar",
            title: "Room to focus",
            body: sidebar_body(sidebar_keys),
            anchor: Some(Anchor::SidebarButton),
            placement: Placement::Below,
            radius: 9.0,
            pad: 3.0,
        },
        TourStop {
            id: "split",
            title: "Two pages, side by side",
            body: "Drag a tab onto the page to split the window, or press ⌃⇧=. ⌃⇧] and ⌃⇧[ move between the panes.".to_owned(),
            anchor: Some(Anchor::Page),
            placement: Placement::Inside,
            radius: 10.0,
            pad: -10.0,
        },
        TourStop {
            id: "done",
            title: "You're all set",
            body: "Everything else is in the menu bar and in Settings (⌘,). You can take this tour again from the Help menu.".to_owned(),
            anchor: None,
            placement: Placement::Below,
            radius: radius::control(),
            pad: 4.0,
        },
    ]
}
