use crate::BrowserTheme;

pub const MAX_WIDTH: f32 = 970.;
pub const HEADING_GAP: f32 = 18.;
pub const CONTENT_GAP: f32 = 32.;
pub const SEARCH_WIDTH: f32 = 244.;
pub const SEARCH_HEIGHT: f32 = 37.;
pub const SEARCH_HINT_WIDTH: f32 = 36.;
pub const SEARCH_HINT_HEIGHT: f32 = 24.;
pub const SEARCH_HINT_RADIUS: f32 = 5.;
pub const SEARCH_HINT_OPACITY: f32 = 0.065;
pub const SEARCH_GAP: f32 = 10.;
pub const FOLDER_FRAME: f32 = 19.;
pub const BOARD_INSET: f32 = 70. / 1072.;
pub const CHIP_HEIGHT: f32 = 33.;
pub const CHIP_SPACE: f32 = 12.;
pub const CHIP_PADDING: f32 = 13.;
pub const CHIP_GAP: f32 = 7.;
pub const CHIP_HOVER_OPACITY: f32 = 0.8;
pub const GRID_SPACE: f32 = 20.;
pub const GRID_TOP: f32 = 25.;
pub const COVER_HEIGHT: f32 = 151.;
pub const LABEL_GAP: f32 = 12.;
pub const LABEL_HEIGHT: f32 = 39.;
pub const CARD_HEIGHT: f32 = COVER_HEIGHT + LABEL_GAP + LABEL_HEIGHT;
pub const GRID_ROW: f32 = CARD_HEIGHT + 24.;
pub const TILE_PADDING: f32 = 3.;
pub const MAIN_TEXT: f32 = 16.;
pub const DETAIL: f32 = 13.;
pub const ACTION_TEXT: f32 = 14.;
pub const ACTION_PAD: f32 = 16.;
pub const ACTION_ICON: f32 = 14.;
pub const ACTION_HOVER_OPACITY: f32 = 0.88;
pub const ACTION_PRESS_OPACITY: f32 = 0.72;
pub const HISTORY_BAR: f32 = 45.;
pub const HISTORY_DAY: f32 = 53.;
pub const HISTORY_DAY_LINE: f32 = 19.;
pub const HISTORY_CHECK_OPACITY: f32 = 0.67;
pub const HISTORY_ACTION_PRESS_OPACITY: f32 = 0.68;
pub const HISTORY_TIME_TEXT: f32 = 12.;
pub const HISTORY_ROW: f32 = 49.;
pub const HISTORY_GAP: f32 = 18.;
pub const HISTORY_ICON: f32 = 17.;
pub const HISTORY_TITLE: f32 = 14.5;
pub const HISTORY_CHECK: f32 = 15.;
pub const HISTORY_TIME: f32 = 39.;
pub const HISTORY_RULE: f32 = 50.;
pub const FILE_ROW: f32 = 77.;
pub const FILE_ACTIVE: f32 = 101.;
pub const FILE_ICON: f32 = 43.;
pub const FILE_GLYPH: f32 = 21.;
pub const FILE_BADGE_RADIUS: f32 = 10.;
pub const FILE_BADGE_OPACITY: f32 = 0.105;
pub const FILE_TITLE: f32 = 15.;
pub const FILE_FOOTER: f32 = 14.;
pub const FILE_PAD: f32 = 24.;
pub const FILE_SPACE: f32 = 19.;
pub const FILE_BUTTON: f32 = 34.;
pub const FILE_ACTION_GAP: f32 = 12.;
pub const FILE_TRAILING_PAD: f32 = 18.;
pub const FILE_PROGRESS_INSET: f32 = 44.;
pub const FILE_PROGRESS_DARK: f32 = 0.075;
pub const FILE_PROGRESS_LIGHT: f32 = 0.046;
pub const FILE_SECTION: f32 = 33.;
pub const FILE_GROUP_SPACE: f32 = 30.;
pub const FILE_RULE: f32 = 80.;
pub const PROGRESS: f32 = 5.;

pub fn panel_radius(theme: BrowserTheme) -> f32 {
    match theme {
        BrowserTheme::Lagoon => 21.,
        BrowserTheme::Carbon => 10.,
        BrowserTheme::Canoe => 15.,
    }
}

pub fn chip_radius(theme: BrowserTheme) -> f32 {
    if theme == BrowserTheme::Carbon {
        8.
    } else {
        18.
    }
}

pub fn tile_radius(theme: BrowserTheme) -> f32 {
    heading(theme)[2]
}

pub fn columns(width: f32) -> usize {
    if width >= 660. {
        3
    } else if width >= 420. {
        2
    } else {
        1
    }
}

pub fn heading(theme: BrowserTheme) -> [f32; 3] {
    match theme {
        BrowserTheme::Lagoon => [52., 36., 14.],
        BrowserTheme::Carbon => [57., 36., 7.],
        BrowserTheme::Canoe => [57., 42., 11.],
    }
}
