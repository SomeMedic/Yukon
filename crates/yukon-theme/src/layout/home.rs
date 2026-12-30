use crate::{BrowserTheme, RgbaColor, tokens::ShadowLevel};

pub mod scenes;

pub const CUSTOM_GLASS_BRIGHTNESS: f32 = 0.58;

pub fn custom_wallpaper_wash(theme: BrowserTheme, dark: bool) -> (f32, RgbaColor, RgbaColor) {
    if theme == BrowserTheme::Lagoon {
        return (180., RgbaColor::black(0.38), RgbaColor::black(0.04));
    }
    let surface = theme.colors(dark).surface;
    (
        90.,
        surface.with_alpha(if dark { 0.55 } else { 0.64 }),
        surface.with_alpha(0.03),
    )
}
pub const LAGOON_BADGE: f32 = 62.0;
pub const LAGOON_TITLE: f32 = 64.0;
pub const LAGOON_TRACKING: f32 = -4.7;
pub const LAGOON_TITLE_NUDGE: f32 = 2.;
pub const LAGOON_FAVORITE: f32 = 55.0;
pub const LAGOON_TILE: f32 = 74.0;
pub const LAGOON_GAP: f32 = 18.0;
pub const LAGOON_LABEL: f32 = 13.5;
pub const LAGOON_FAVORITES_TOP: f32 = 35.0;
pub const CARBON_RADIUS: f32 = 14.0;
pub const CARBON_CLOCK: f32 = 86.0;
pub const CARBON_TRACKING: f32 = -4.0;
pub const CARBON_TIME_SEPARATOR: f32 = 12.;
pub const CARBON_TIME_DOT: f32 = 8.;
pub const CARBON_TIME_DOT_GAP: f32 = 26.;
pub const CARBON_DAY: f32 = 17.0;
pub const CARBON_DATE: f32 = 16.0;
pub const CARBON_DATE_TOP: f32 = 11.;
pub const CARBON_MARK_ALPHA: f32 = 0.80;
pub const CARBON_EDGE_ALPHA: f32 = 0.07;
pub const CARBON_ROW: f32 = 43.0;
pub const CARBON_LABEL: f32 = 14.0;
pub const CARBON_TITLE: f32 = 18.0;
pub const CARBON_INSET: f32 = 28.0;
pub const CANOE_BADGE: f32 = 67.0;
pub const CANOE_TITLE: f32 = 77.0;
pub const CANOE_TRACKING: f32 = -0.047 * CANOE_TITLE - 1.625;
pub const CANOE_FAVORITES_TOP: f32 = 23.0;
pub const CANOE_ADD: f32 = 25.0;

pub const LAGOON_CORNER_RATIO: f32 = 0.225;
pub const FAVORITE_LIGHT_TILE: RgbaColor = RgbaColor::WHITE;
pub const LAGOON_TILE_EDGE: RgbaColor = RgbaColor::black(0.055);
pub const LAGOON_DARK_TILE: RgbaColor = RgbaColor::hex(0x17171a);
pub const LAGOON_TILE_SHADOW: ShadowLevel = ShadowLevel {
    opacity_dark: 0.20,
    opacity_light: 0.20,
    radius: 6.,
    offset: [0., 4.],
};
pub const LAGOON_CUSTOMIZE: f32 = 42.;
pub const LAGOON_CUSTOMIZE_INSETS: [f32; 2] = [12., 9.];
pub const LAGOON_CENTER_SHIFT: f32 = 7.5;
pub const LAGOON_RAIL_BREAKPOINT: f32 = 900.;
pub const CARBON_BADGE: f32 = 26.;
pub const CARBON_RECENT_TOP: f32 = 39.;
pub const CARBON_RECENT_WIDTH: f32 = 550.;
pub const CARBON_RECENT_ICON: f32 = 19.;
pub const CANOE_LINK_ICON: f32 = 18.;

pub mod tools {
    pub const MAX_WIDTH: f32 = 560.;
    pub const GALLERY_WIDTH: f32 = 1120.;
    pub const GALLERY_HEIGHT: f32 = 720.;
    pub const GALLERY_DETAILS: f32 = 240.;
    pub const GALLERY_ZOOM_DETAILS: f32 = 156.;
    pub const GALLERY_MIN_HEIGHT: f32 = 108.;
    pub const GALLERY_MAX_HEIGHT: f32 = 480.;
    pub const TURN_DISTANCE: f32 = 48.;
    pub const GRID_MIN_WIDTH: f32 = 500.;
    pub const SCENE_MIN_WIDTH: f32 = 340.;
    pub const SCENE_WIDTH: f32 = 178.;
    pub const NARROW_SCENE_WIDTH: f32 = 118.;
    pub const SCENE_CLEARANCE: f32 = 0.72;

    pub fn tile_size(grid: bool, featured: bool, dense: bool) -> (f32, f32) {
        if dense {
            return if featured { (56., 40.) } else { (44., 32.) };
        }
        match (grid, featured) {
            (true, true) => (96., 56.),
            (true, false) => (86., 44.),
            (false, true) => (72., 40.),
            (false, false) => (48., 32.),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HomeLayout {
    pub width: f32,
    pub height: f32,
    pub leading: Option<f32>,
    pub top: f32,
    pub heading: f32,
    pub heading_gap: f32,
}

impl HomeLayout {
    pub const fn of(theme: BrowserTheme) -> Self {
        match theme {
            BrowserTheme::Lagoon => Self {
                width: 614.,
                height: 62.,
                leading: None,
                top: 281.,
                heading: 76.,
                heading_gap: 32.,
            },
            BrowserTheme::Carbon => Self {
                width: 564.,
                height: 57.,
                leading: Some(154.),
                top: 263.,
                heading: 101.,
                heading_gap: 25.,
            },
            BrowserTheme::Canoe => Self {
                width: 540.,
                height: 60.,
                leading: Some(100.),
                top: 176.,
                heading: 88.,
                heading_gap: 19.,
            },
        }
    }
}
