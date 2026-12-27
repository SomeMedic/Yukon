use gpui::Keystroke;
use yukon_state::shortcuts::{Key, Modifiers, Platform, Shortcut};

pub fn shortcut_of(keystroke: &Keystroke) -> Option<Shortcut> {
    shortcut_of_on(Platform::current(), keystroke)
}

pub fn shortcut_of_on(platform: Platform, keystroke: &Keystroke) -> Option<Shortcut> {
    let name = keystroke.key.as_str();
    let key = match name {
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "home" => Key::Home,
        "end" => Key::End,
        "delete" => Key::ForwardDelete,
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "enter" => Key::Enter,
        "space" => Key::Space,
        "escape" => return None,
        other => {
            if let Some(number) = other.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
                Key::Function(number)
            } else {
                let mut chars = other.chars();
                let c = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                Key::Char(c.to_lowercase().next().unwrap_or(c))
            }
        }
    };
    let m = keystroke.modifiers;
    let function_key = matches!(key, Key::Function(_));
    if !(m.platform || m.control || m.alt || function_key) {
        return None;
    }
    let (control, command) = if platform.is_mac() {
        (m.control, m.platform)
    } else {
        (m.platform, m.control)
    };
    Some(Shortcut::new(
        key,
        Modifiers {
            control,
            option: m.alt,
            shift: m.shift,
            command,
            function: m.function && !function_key,
        },
    ))
}

pub fn mouse_stored(button: gpui::MouseButton, modifiers: gpui::Modifiers) -> Option<Vec<String>> {
    let key = match button {
        gpui::MouseButton::Middle => "mouse:middle",
        gpui::MouseButton::Navigate(gpui::NavigationDirection::Back) => "mouse:4",
        gpui::MouseButton::Navigate(gpui::NavigationDirection::Forward) => "mouse:5",
        _ => return None,
    };
    let mut stored = vec![key.to_owned()];
    for (on, name) in [
        (modifiers.control, "control"),
        (modifiers.alt, "option"),
        (modifiers.shift, "shift"),
        (modifiers.platform, "command"),
    ] {
        if on {
            stored.push(name.to_owned());
        }
    }
    Some(stored)
}
