use crate::BrowserTheme;

pub const HEADER: f32 = 45.;
pub const MIN_BODY: f32 = 64.;
pub const GRID_GAP: f32 = 24.;
pub const ROW_GAP: f32 = 21.;
pub const TITLE_GAP: f32 = 10.;
pub const LABEL: f32 = 22.;
pub const LIST_ROW: f32 = 83.;
pub const LIST_COLUMN: f32 = 435.;
pub const LIST_THUMB: [f32; 2] = [96., 55.];
pub const GRID_LABEL: f32 = 14.5;
pub const LIST_LABEL: f32 = 16.;
pub const SEARCH_LABEL: f32 = 15.;
pub const DOMAIN: f32 = 14.;
pub const PANE_DOMAIN: f32 = 13.;
pub const SECTION: f32 = 36.;
pub const ADD: f32 = 60.;
pub const CELL_INSET: f32 = 5.;
pub const SELECTED: f32 = 2.;
pub const SELECTED_OFFSET: f32 = 3.;
pub const SHORTCUT_HEIGHT: f32 = 24.;
pub const SHORTCUT_PADDING: f32 = 7.;
pub const SHORTCUT_RADIUS: f32 = 5.;
pub const SHORTCUT_LABEL: f32 = 13.;
pub const LIST_RADIUS: f32 = 11.;
pub const GRID_DASH: f32 = 1.2;
pub const GRID_DASH_LENGTH: f32 = 5.;
pub const LIST_CLOSE_GAP: f32 = 10.;
pub const LIST_CLOSE_INSET: f32 = 5.;

pub fn header_height(height: f32) -> f32 {
    if height >= HEADER + MIN_BODY {
        HEADER
    } else {
        0.
    }
}

pub fn corner(theme: BrowserTheme) -> f32 {
    match theme {
        BrowserTheme::Lagoon => 21.,
        BrowserTheme::Carbon => 10.,
        BrowserTheme::Canoe => 15.,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overview {
    pub width: f32,
    pub columns: usize,
    pub preview: [f32; 2],
    pub heading: f32,
    pub heading_height: f32,
    pub top: f32,
    pub search: f32,
    pub search_corner: f32,
    pub corner: f32,
    pub list: bool,
}

impl Overview {
    pub fn fit(theme: BrowserTheme, width: f32, height: f32, list: bool, tabs: usize) -> Self {
        let margin = if width < 600. { 16. } else { 52.5 };
        let available = (width - 2. * margin).max(1.);
        let width = if list {
            available.min(913.)
        } else if theme == BrowserTheme::Lagoon {
            available
        } else {
            available.min(1080.)
        };
        let columns = if list || width < 395. {
            1
        } else if width < 660. {
            2
        } else {
            3
        };
        let cell = (width - (columns - 1) as f32 * GRID_GAP) / columns as f32;
        let paper = theme == BrowserTheme::Canoe;
        let preview = if list {
            LIST_THUMB
        } else {
            [cell, cell * if paper { 0.53 } else { 0.565 }]
        };
        let (heading, heading_height) = if paper { (41., 47.) } else { (35., 42.) };
        let content = heading_height + 2. * 24. + 48. + 26. + LIST_ROW * tabs as f32 + ADD;
        Self {
            width,
            columns,
            preview,
            list,
            top: if height < 460. {
                12.
            } else if list {
                ((height - content) / 2.).max(20.)
            } else {
                32.
            },
            heading,
            heading_height,
            search: if list { 48. } else { 42. },
            search_corner: if theme == BrowserTheme::Lagoon {
                22.
            } else if list {
                11.
            } else {
                12.
            },
            corner: if list { 7. } else { corner(theme) },
        }
    }

    pub fn row_height(&self) -> f32 {
        if self.list {
            LIST_ROW
        } else {
            self.preview[1] + TITLE_GAP + LABEL + ROW_GAP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_matches_the_three_boards_and_stays_inside_a_narrow_window() {
        let lagoon = Overview::fit(BrowserTheme::Lagoon, 1072., 769., false, 5);
        assert_eq!(lagoon.width, 967.);
        assert_eq!(lagoon.columns, 3);
        assert_eq!(lagoon.heading_height, 42.);
        let carbon = Overview::fit(BrowserTheme::Carbon, 1284., 784., true, 5);
        assert_eq!(carbon.preview, [96., 55.]);
        assert_eq!(carbon.row_height(), 83.);
        let canoe = Overview::fit(BrowserTheme::Canoe, 1336., 719., false, 5);
        assert_eq!(canoe.preview[0], 344.);
        assert_eq!(canoe.heading_height, 47.);
        for theme in BrowserTheme::ALL {
            for width in 250..2200 {
                let m = Overview::fit(theme, width as f32, 700., false, 4);
                let footprint = m.columns as f32 * m.preview[0] + (m.columns - 1) as f32 * GRID_GAP;
                assert!((footprint - m.width).abs() < 0.001 && footprint <= width as f32);
            }
        }
    }
}
