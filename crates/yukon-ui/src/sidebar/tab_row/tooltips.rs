use crate::primitives::icons::Icon;
use crate::window::chrome::Chrome;
use yukon_state::tabs::Tab;

pub struct CloseControl {
    pub glyph: Icon,
    pub tooltip: String,
}

fn shortcut_tip(c: &Chrome, command: &str, title: &str) -> String {
    match crate::keybindings::hint(c.state, command) {
        Some(keys) => format!("{title} {keys}"),
        None => title.to_owned(),
    }
}

pub fn close_control(c: &Chrome, tab: &Tab) -> CloseControl {
    if !c.state.in_pinned_container(tab.id.as_str()) {
        return CloseControl {
            glyph: Icon::XMark,
            tooltip: shortcut_tip(c, "closeTab", "Close Tab"),
        };
    }
    if !tab.page.has_page() {
        CloseControl {
            glyph: Icon::XMark,
            tooltip: "Remove Pinned Tab".to_owned(),
        }
    } else {
        CloseControl {
            glyph: Icon::Minus,
            tooltip: shortcut_tip(c, "closeTab", "Unload Tab"),
        }
    }
}

pub(super) fn pinned_url_tooltip(c: &Chrome) -> String {
    shortcut_tip(c, "returnToPinnedUrl", crate::i18n::t("Back to Pinned URL"))
}

pub(super) fn new_tab_tooltip(c: &Chrome) -> String {
    let title = shortcut_tip(c, "newTab", crate::i18n::t("New Tab"));
    crate::i18n::tf(
        "{title} — {key}-click to open in Split View",
        &[
            ("title", &title),
            ("key", crate::platform_copy::ALT_KEY_LABEL),
        ],
    )
}
