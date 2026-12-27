use crate::tokens::ShadowLevel;
use crate::{BrowserTheme, RgbaColor};

pub const FIELD_HEIGHT: f32 = 66.;
pub const FOOTER_HEIGHT: f32 = 49.;
pub const LIST_INSET: f32 = 10.;
pub const VISIBLE_ROWS: usize = 5;
pub const KEY_HEIGHT: f32 = 24.;
pub const KEY_RADIUS: f32 = 5.;
pub const KEY_INSET: f32 = 7.;
pub const KEY_ALPHA: f32 = 0.065;
pub const ROW_GAP: f32 = 2.;
pub const GROUP_HEIGHT: f32 = 32.;
pub const ROW_PAD: f32 = 14.;
pub const ICON_GAP: f32 = 13.;
pub const ICON_BOX: f32 = 22.;
pub const RESULT_FAVICON: f32 = 19.;
pub const LAGOON_TOP: f32 = 88.;
pub const LAGOON_RAIL: f32 = 260.;
pub const CARBON_RAIL: f32 = 58.;
pub const CARBON_LIFT: f32 = 53.;
pub const CANOE_BOTTOM: f32 = 14.;
pub const FIELD_PAD: f32 = 21.;
pub const BUTTON: f32 = 36.;
pub const HERO_BUTTON: f32 = 40.;
pub const SELECTED_DETAIL_ALPHA: f32 = 0.86;
pub const ACCENT_PRESSED_ALPHA: f32 = 0.78;
pub const CANOE_HOVER_ALPHA: f32 = 0.93;
pub const CANOE_PRESSED_ALPHA: f32 = 0.82;
pub const CANOE_HOME_SHADOW_ALPHA: f32 = 0.14;
pub const CARBON_HOME_FILL_ALPHA: f32 = 0.95;
pub const CANOE_ACTION: RgbaColor = RgbaColor::hex(0xE73E19);
pub const CANOE_FIELD: RgbaColor = RgbaColor::hex(0xFFFBF0);
pub const CANOE_PANEL: RgbaColor = RgbaColor::hex(0xFFFAED);

pub const fn placeholder_alpha(theme: BrowserTheme, glass: bool) -> f32 {
    match (theme, glass) {
        (BrowserTheme::Lagoon, true) => 0.94,
        (BrowserTheme::Carbon, _) => 0.73,
        _ => 0.72,
    }
}

pub const fn private_glass_alpha(dark: bool) -> f32 {
    if dark { 0.82 } else { 0.80 }
}

pub const fn field_outline(theme: BrowserTheme, home: bool) -> Option<(f32, f32)> {
    match (theme, home) {
        (BrowserTheme::Canoe, true) => Some((0.88, 1.3)),
        (BrowserTheme::Canoe, false) => Some((super::CANOE_PAGE_EDGE_ALPHA, 1.2)),
        (BrowserTheme::Carbon, true) => Some((0.18, 1.)),
        _ => None,
    }
}

pub const fn lagoon_glass_tint(dark: bool) -> RgbaColor {
    RgbaColor::rgba8(0, 0, 0, if dark { 0.42 } else { 0.09 })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchLayout {
    pub width: f32,
    pub radius: f32,
    pub row: f32,
    pub row_radius: f32,
    pub text: f32,
    pub home_text: f32,
    pub home_radius: f32,
    pub home_inset: f32,
    pub shadow: ShadowLevel,
}

impl SearchLayout {
    pub const fn of(theme: BrowserTheme) -> Self {
        const fn shadow(opacity: f32, radius: f32, y: f32) -> ShadowLevel {
            ShadowLevel {
                opacity_dark: opacity,
                opacity_light: opacity,
                radius,
                offset: [0., y],
            }
        }
        match theme {
            BrowserTheme::Lagoon => Self {
                width: 684.,
                radius: 30.,
                row: 50.,
                row_radius: 15.,
                text: 19.,
                home_text: 19.,
                home_radius: 31.,
                home_inset: 23.,
                shadow: shadow(0.18, 24., 12.),
            },
            BrowserTheme::Carbon => Self {
                width: 638.,
                radius: 17.,
                row: 45.,
                row_radius: 10.,
                text: 19.,
                home_text: 17.,
                home_radius: 14.,
                home_inset: 17.,
                shadow: shadow(0.48, 35., 20.),
            },
            BrowserTheme::Canoe => Self {
                width: 704.,
                radius: 23.,
                row: 50.,
                row_radius: 10.,
                text: 21.,
                home_text: 18.,
                home_radius: 32.,
                home_inset: 20.,
                shadow: shadow(0.24, 21., 9.),
            },
        }
    }

    pub fn list_height(self, rows: usize, group: bool) -> f32 {
        if rows == 0 {
            return 0.;
        }
        LIST_INSET * 2.
            + self.row * rows as f32
            + ROW_GAP * (rows - 1) as f32
            + if group { GROUP_HEIGHT } else { 0. }
    }
}

pub const fn scrim(theme: BrowserTheme, dark: bool) -> RgbaColor {
    if dark {
        RgbaColor::rgba8(0, 0, 0, 0.58)
    } else if matches!(theme, BrowserTheme::Canoe) {
        RgbaColor::rgba8(25, 40, 50, 0.28)
    } else {
        RgbaColor::rgba8(0, 0, 0, 0.14)
    }
}
