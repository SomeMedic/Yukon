use gpui::{AnyElement, App, BackdropAppearance, IntoElement, Window};
use gpui_macos::{GlassSwitch, SwitchState};

use super::{Toggle, ToggleLook};

fn glass_switch(look: ToggleLook) -> GlassSwitch {
    match look {
        ToggleLook::Form | ToggleLook::Appearance => GlassSwitch::Small,
        ToggleLook::NativeForm | ToggleLook::Panel => GlassSwitch::Mini,
    }
}

pub(super) fn dimensions(look: ToggleLook, glass: bool) -> (f32, f32) {
    if glass && look != ToggleLook::Appearance {
        return glass_switch(look).dimensions();
    }
    let metrics = look.metrics();
    (metrics.width, metrics.height)
}

pub(super) fn native_switch(
    toggle: &Toggle,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !toggle.p.glass || toggle.look == ToggleLook::Appearance {
        return None;
    }
    let handler = toggle.on_toggle.clone()?;
    let spec = SwitchState {
        id: toggle.id.clone(),
        backing: toggle.p.panel.into(),
        label: toggle.label.clone().map(crate::i18n::shared),
        on: toggle.on,
        enabled: !toggle.disabled,
        asks_first: toggle.asks_first,
        appearance: if toggle.p.dark {
            BackdropAppearance::Dark
        } else {
            BackdropAppearance::Light
        },
    };
    glass_switch(toggle.look)
        .element(spec, handler, window, cx)
        .map(IntoElement::into_any_element)
}
