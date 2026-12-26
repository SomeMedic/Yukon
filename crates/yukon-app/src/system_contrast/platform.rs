pub(crate) fn display_options() -> yukon_ui::look::DisplayOptions {
    yukon_ui::look::DisplayOptions {
        increase_contrast: false,
        reduce_transparency: false,
    }
}

pub(crate) fn reduce_motion() -> bool {
    false
}

pub(crate) use crate::platform::observe_contrast as observe;
