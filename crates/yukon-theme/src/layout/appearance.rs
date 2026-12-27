use crate::BrowserTheme;

pub const BOARD_MAX: f32 = 1055.;
pub const GUTTER: f32 = 49.;
pub const COLUMN_GAP: f32 = 40.;
pub const NAV_WIDTH: f32 = 199.;
pub const NAV_ROW: f32 = 40.;
pub const NAV_GAP: f32 = 4.;
pub const NAV_INSET: f32 = 11.;
pub const NAV_ICON: f32 = 15.;
pub const NAV_LABEL: f32 = 14.5;
pub const NAV_HEADING: f32 = 26.;
pub const NAV_TITLE_HEIGHT: f32 = 31.;
pub const NAV_HEADER_GAP: f32 = 29.;
pub const TITLE_GAP: f32 = 27.;
pub const SECTION_TITLE: f32 = 16.;
pub const SECTION_HEIGHT: f32 = 19.;
pub const PREVIEW_GAP: f32 = 17.;
pub const PREVIEW_INSET: f32 = 5.;
pub const PREVIEW_STROKE: f32 = 2.5;
pub const PREVIEW_RATIO: f32 = 1. / 0.604;
pub const PREVIEW_LABEL_HEIGHT: f32 = 19.5;
pub const PREVIEW_LABEL_GAP: f32 = 11.;
pub const PREVIEW_TITLE_GAP: f32 = 13.;
pub const LABEL: f32 = 15.;
pub const LABEL_HEIGHT: f32 = 18.;
pub const CHECK_GAP: f32 = 7.;
pub const CHECK_WIDTH: f32 = 19.5;
pub const SEGMENT_INSET: f32 = 3.;
pub const SEGMENT_GAP: f32 = 1.;
pub const SEGMENT_LABEL: f32 = 13.5;
pub const SEGMENT_PAD: f32 = 15.;
pub const SEGMENT_HEIGHT: f32 = 32.;
pub const SEGMENT_MARGIN: f32 = 24.;
pub const PANEL_GAP: f32 = 12.;
pub const ROW_HEIGHT: f32 = 55.;
pub const ROW_PAD: f32 = 20.;
pub const ROW_GAP: f32 = 12.;
pub const ROW_RULE: f32 = 48.;
pub const RULE_HEIGHT: f32 = 0.8;
pub const SWITCH_WIDTH: f32 = 39.;
pub const SWITCH_HEIGHT: f32 = 23.;
pub const SWITCH_KNOB: f32 = 18.;
pub const SWITCH_PAD: f32 = 2.5;

pub const fn tile(theme: BrowserTheme) -> f32 {
    match theme {
        BrowserTheme::Lagoon => 14.,
        BrowserTheme::Carbon => 7.,
        BrowserTheme::Canoe => 11.,
    }
}

pub const fn panel(theme: BrowserTheme) -> f32 {
    match theme {
        BrowserTheme::Lagoon => 21.,
        BrowserTheme::Carbon => 10.,
        BrowserTheme::Canoe => 15.,
    }
}

pub const fn tracking(theme: BrowserTheme, size: f32) -> f32 {
    match theme {
        BrowserTheme::Canoe => -size * 0.047,
        _ => -size * 0.024,
    }
}

pub const fn title(theme: BrowserTheme) -> (f32, f32) {
    match theme {
        BrowserTheme::Canoe => (36., 41.),
        _ => (32., 38.),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub width: f32,
    pub nav: f32,
    pub gap: f32,
    pub top: f32,
}

impl Board {
    pub fn for_width(width: f32) -> Self {
        let (margin, nav, gap, top) = if width >= 840. {
            (GUTTER, NAV_WIDTH, COLUMN_GAP, GUTTER)
        } else if width >= 545. {
            (20., 44., 24., 32.)
        } else {
            (12., 0., 0., 18.)
        };
        Self {
            width: (width - margin * 2.).clamp(0., BOARD_MAX),
            nav,
            gap,
            top,
        }
    }

    pub fn content(self) -> f32 {
        self.width - self.nav - self.gap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_artboards_use_the_full_appearance_column() {
        for (theme, content) in BrowserTheme::ALL.into_iter().zip([735., 816., 816.]) {
            let [left, _, right, _] = theme.insets(1360.);
            let board = Board::for_width(1360. - left - right);
            assert_eq!(board.content(), content);
            assert_eq!(board.top, 49.);
            assert_eq!(board.nav, 199.);
        }
    }

    #[test]
    fn narrow_and_split_views_have_room_for_controls() {
        for width in 320..=1680 {
            let board = Board::for_width(width as f32);
            assert!(board.width <= width as f32);
            assert!(board.content() >= 296.);
            assert!(board.nav == 0. || board.nav >= NAV_ROW);
        }
    }
}
