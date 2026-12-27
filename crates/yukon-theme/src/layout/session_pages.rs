use crate::{BrowserTheme, RgbaColor};

pub const LINK: f32 = 14.;
pub const PRIVATE_HEADER: f32 = 62.;
pub const PRIVATE_TAB_LABEL: f32 = 15.;
pub const PRIVATE_TAB_WIDTH: f32 = 254.;
pub const PRIVATE_TAB_ICON: f32 = 19.;
pub const HINT: f32 = 17.;
pub const FIELD_HEIGHT: f32 = 56.;
pub const SUMMARY_WIDTH: f32 = 552.;
pub const PRIVATE_SYMBOL_GAP: f32 = 22.;
pub const PRIVATE_SUMMARY_GAP: f32 = 14.;
pub const PRIVATE_SUMMARY_LINE: f32 = 25.;
pub const PRIVATE_WASH: [RgbaColor; 3] = [
    RgbaColor::hex(0x261144).with_alpha(0.58),
    RgbaColor::hex(0x112348).with_alpha(0.61),
    RgbaColor::hex(0x100B23).with_alpha(0.47),
];

#[derive(Clone, Copy)]
pub struct PrivateLayout {
    pub field: f32,
    pub leading: f32,
    pub bar_y: f32,
    pub radius: f32,
    pub symbol: f32,
    pub heading: f32,
    pub badge: f32,
}

impl PrivateLayout {
    pub const fn of(theme: BrowserTheme) -> Self {
        match theme {
            BrowserTheme::Lagoon => Self {
                field: 600.,
                leading: 0.,
                bar_y: 442.,
                radius: 38.,
                symbol: 52.,
                heading: 48.,
                badge: 19.,
            },
            BrowserTheme::Carbon => Self {
                field: SUMMARY_WIDTH,
                leading: 175.,
                bar_y: 439.,
                radius: 12.,
                symbol: 47.,
                heading: 48.,
                badge: 9.,
            },
            BrowserTheme::Canoe => Self {
                field: SUMMARY_WIDTH,
                leading: 124.,
                bar_y: 382.,
                radius: 31.,
                symbol: 47.,
                heading: 49.,
                badge: 19.,
            },
        }
    }
}

pub fn private_accent(theme: BrowserTheme, dark: bool) -> RgbaColor {
    match theme {
        BrowserTheme::Lagoon => RgbaColor::WHITE,
        BrowserTheme::Carbon if dark => RgbaColor::hex(0xD2C7FF),
        BrowserTheme::Carbon => RgbaColor::hex(0x513788),
        BrowserTheme::Canoe => theme.colors(dark).accent,
    }
}

pub const OFFLINE_ICON: f32 = 46.;
pub const OFFLINE_TEXT: f32 = 16.;
pub const OFFLINE_RISE: f32 = 24.;
pub const ACTION_HEIGHT: f32 = 37.;
pub const ACTION_INSET: f32 = 16.;
pub const ACTION_GAP: f32 = 12.;

pub fn offline_heading(theme: BrowserTheme) -> f32 {
    if theme == BrowserTheme::Canoe {
        36.
    } else {
        32.
    }
}

pub fn private_tracking(theme: BrowserTheme, size: f32) -> f32 {
    if theme == BrowserTheme::Canoe {
        -0.057 * size
    } else {
        -0.04 * size
    }
}

pub fn offline_tracking(theme: BrowserTheme, size: f32) -> f32 {
    if theme == BrowserTheme::Canoe {
        -0.068 * size
    } else {
        -0.036 * size
    }
}

pub fn action_radius(theme: BrowserTheme) -> f32 {
    if theme == BrowserTheme::Carbon {
        8.
    } else {
        22.
    }
}
