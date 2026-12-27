pub const COMPACT_FILL: f32 = 0.065;
pub const SUBTLE_FILL: f32 = 0.046;

pub mod lagoon {
    pub const EDGE: f32 = 15.;
    pub const WIDTH: f32 = 244.;
    pub const CORNER: f32 = 28.;
    pub const INSET: f32 = 11.;
    pub const INNER: f32 = WIDTH - 2. * INSET;
    pub const HEADER_HEIGHT: f32 = 52.;
    pub const FOOTER_HEIGHT: f32 = 49.;
    pub const PROFILE_SIZE: f32 = 30.;
    pub const PROFILE_TEXT: f32 = 16.;
    pub const SECTION_TEXT: f32 = 13.;
    pub const SECTION_HEIGHT: f32 = 19.;
    pub const SECTION_GAP: f32 = 7.5;
    pub const TABS_MARGIN: f32 = 24.5;
    pub const TOGGLE_INSET: f32 = 10.5;
    pub const FOLDER_HEIGHT: f32 = 40.;
    pub const ROW_TEXT: f32 = 14.5;
    pub const ROW_HEIGHT: f32 = 42.;
    pub const ROW_CORNER: f32 = 14.;
    pub const ROW_ICON_BOX: f32 = 22.;
    pub const ROW_ICON: f32 = 18.;
    pub const ROW_CLOSE_INSET: f32 = 7.;
    pub const ROW_CLOSE_ICON: f32 = 11.5;

    pub const PROFILE_GAP: f32 = 25.;
    pub const WATER_SECONDARY: f32 = 0.78;
    pub const WATER_HOVER: f32 = 0.12;
    pub const WATER_PRESSED: f32 = 0.18;
    pub const WATER_SELECTED: f32 = 0.23;
    pub const PAGE_SECONDARY: f32 = 0.62;

    pub fn panel_tint(dark: bool, page: Option<crate::RgbaColor>) -> crate::RgbaColor {
        let hex = crate::RgbaColor::hex;
        match (dark, page) {
            (false, Some(site)) => hex(0xfffaef).mix(site, 0.09).with_alpha(0.58),
            (true, Some(site)) => hex(0x100f0d).mix(site, 0.14).with_alpha(0.65),
            (false, None) => hex(0xe4effc).with_alpha(0.58),
            (true, None) => hex(0x030d1b).with_alpha(0.65),
        }
    }

    #[cfg(test)]
    #[test]
    fn regular_rail_keeps_the_page_tint_in_the_correct_lightness_range() {
        use crate::{BrowserTheme, RgbaColor, lagoon_page_tint};
        for dark in [false, true] {
            let palette = BrowserTheme::Lagoon.colors(dark);
            let water = panel_tint(dark, None);
            let web = panel_tint(dark, Some(lagoon_page_tint(None)[0]));
            assert_ne!(water, web);
            assert!(water.b > water.r);
            assert!(web.r > web.b);
            for site in [RgbaColor::BLACK, RgbaColor::WHITE, RgbaColor::hex(0x005aff)] {
                for tint in [water, web, panel_tint(dark, Some(site))] {
                    assert!(tint.a > 0. && tint.a < 1.);
                    let material = tint.over(palette.panel);
                    assert!(palette.text.contrast_ratio(material) >= 4.5);
                }
            }
        }
    }
}

pub mod overview {
    pub const VIEW_SWITCH_FILL: f32 = 0.52;
    pub const GRID_ICON_GAP: f32 = 9.;
    pub const SHORTCUT_COLUMN_INSET: f32 = 46.;

    pub const fn active_row_fill(dark: bool) -> f32 {
        if dark { 0.075 } else { super::SUBTLE_FILL }
    }
}

pub mod toolbar {
    pub const CARBON_ICON: f32 = 0.82;
    pub const CARBON_DIVIDER: f32 = 0.18;
    pub const CANOE_HOME_FILL: f32 = 0.94;
    pub const CANOE_DISABLED_HISTORY: f32 = 0.47;
    pub const DISABLED_ICON: f32 = 0.48;
    pub const SECURITY_ICON: f32 = 0.58;
    pub const ADDRESS_EDGE: f32 = 0.06;
    pub const PRIVATE_BADGE_FILL: f32 = 0.15;
    pub const PRIVATE_GAP: f32 = 11.;
    pub const PRIVATE_COMPACT_GAP: f32 = 3.;

    pub const fn address_fill(narrow: bool) -> f32 {
        if narrow {
            super::COMPACT_FILL
        } else {
            super::SUBTLE_FILL
        }
    }
}
