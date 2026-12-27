use crate::RgbaColor;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserTheme {
    #[default]
    Lagoon,
    Carbon,
    Canoe,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrowserColors {
    pub accent: RgbaColor,
    pub on_accent: RgbaColor,
    pub text: RgbaColor,
    pub secondary: RgbaColor,
    pub surface: RgbaColor,
    pub panel: RgbaColor,
    pub chrome: RgbaColor,
    pub selected: RgbaColor,
    pub divider: RgbaColor,
    pub error: RgbaColor,
    pub success: RgbaColor,
}

impl BrowserTheme {
    pub const ALL: [Self; 3] = [Self::Lagoon, Self::Carbon, Self::Canoe];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Lagoon => "Lagoon",
            Self::Carbon => "Carbon",
            Self::Canoe => "Canoe",
        }
    }

    pub const fn narrow(self, width: f32) -> bool {
        width < crate::layout::home::LAGOON_RAIL_BREAKPOINT
    }

    pub const fn insets(self, width: f32) -> [f32; 4] {
        match (self, self.narrow(width)) {
            (Self::Lagoon, false) => [273., 68., 15., 15.],
            (Self::Carbon, false) => [66., 58., 10., 10.],
            (Self::Canoe, false) => [12., 54., 12., 79.],
            (Self::Lagoon, true) => [12., 62., 12., 12.],
            (Self::Carbon, true) => [55., 62., 10., 12.],
            (Self::Canoe, true) => [12., 62., 12., 69.],
        }
    }

    pub const fn radius(self) -> f32 {
        match self {
            Self::Lagoon => 22.,
            Self::Carbon => 12.,
            Self::Canoe => 13.,
        }
    }

    pub fn colors(self, dark: bool) -> BrowserColors {
        let hex = RgbaColor::hex;
        let (accent, surface, panel) = match (self, dark) {
            (Self::Lagoon, false) => (0x006BE2, 0xF9FAFC, 0xFFFFFF),
            (Self::Lagoon, true) => (0x74BFFF, 0x131B27, 0x232E3C),
            (Self::Carbon, false) => (0x564F9E, 0xF8F8FA, 0xFFFFFF),
            (Self::Carbon, true) => (0xC5BEF9, 0x0B0B0D, 0x1B1B1E),
            (Self::Canoe, false) => (0xC7371C, 0xFFFAF0, 0xFFF6E5),
            (Self::Canoe, true) => (0xFFAF69, 0x101A31, 0x1B2B47),
        };
        let canoe = matches!(self, Self::Canoe);
        let (text, secondary, chrome) = match (canoe, dark) {
            (true, false) => (0x192832, 0x72604C, 0xFFF6E5),
            (true, true) => (0xFFEBC4, 0xC4BFD1, 0x0A1429),
            (false, false) => (0x101114, 0x62656E, 0xEDEDF2),
            (false, true) => (0xFAFAFA, 0xADB3BF, 0x121214),
        };
        BrowserColors {
            accent: hex(accent),
            on_accent: hex(if dark { 0x0C1423 } else { 0xFFFFFF }),
            text: hex(text),
            secondary: hex(secondary),
            surface: hex(surface),
            panel: hex(panel),
            chrome: hex(chrome),
            selected: if canoe {
                hex(if dark { 0x3E4666 } else { 0xF9DFBE })
            } else {
                hex(accent).with_alpha(if dark { 0.18 } else { 0.105 })
            },
            divider: if dark {
                RgbaColor::white(0.14)
            } else if canoe {
                hex(text).with_alpha(0.21)
            } else {
                RgbaColor::black(0.12)
            },
            error: hex(if dark { 0xFF958B } else { 0xC83A36 }),
            success: hex(if dark { 0x8DDFBA } else { 0x187052 }),
        }
    }
}

pub fn lagoon_page_tint(reported: Option<RgbaColor>) -> [RgbaColor; 2] {
    let neutral = RgbaColor::hex(0x392F23);
    let color = reported.map_or(neutral, |color| {
        let weight = ((color.luminance() - 0.12) / 0.74).clamp(0., 1.);
        color.with_alpha(1.).mix(neutral, weight)
    });
    [
        color.mix(RgbaColor::white(1.), 0.09),
        color.mix(RgbaColor::black(1.), 0.28),
    ]
}

pub fn water_glass_colors(dark: bool, sidebar: bool) -> [RgbaColor; 4] {
    let shade = RgbaColor::hex(0x02213A);
    let depth = if dark {
        0.14
    } else if sidebar {
        0.38
    } else {
        0.19
    };
    [
        shade.with_alpha(0.30),
        shade.with_alpha(depth),
        RgbaColor::white(if dark { 0.07 } else { 0.09 }),
        RgbaColor::white(0.37),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_page_headers_keep_the_lagoon_backdrop_visible() {
        let fallback = lagoon_page_tint(None);
        assert_eq!(lagoon_page_tint(Some(RgbaColor::white(1.))), fallback);
        assert_eq!(lagoon_page_tint(Some(RgbaColor::hex(0xfaf9f4))), fallback);
        let blue = lagoon_page_tint(Some(RgbaColor::hex(0x032452)));
        assert_ne!(blue, fallback);
        assert!(blue[0].luminance() > blue[1].luminance());
    }

    #[test]
    fn themes_round_trip_by_name_without_binding_the_color_scheme() {
        for theme in BrowserTheme::ALL {
            let name = theme.name().to_lowercase();
            let value = serde_json::json!(theme);
            assert_eq!(value, name);
            assert_eq!(
                serde_json::from_value::<BrowserTheme>(value).unwrap(),
                theme
            );
            assert_ne!(theme.colors(false).accent, theme.colors(true).accent);
        }
    }

    #[test]
    fn artboards_reserve_the_full_page_and_split_gutter() {
        for (index, theme) in BrowserTheme::ALL.into_iter().enumerate() {
            let [x, y, right, bottom] = theme.insets(1360.);
            assert_eq!(
                [1360. - x - right, 852. - y - bottom],
                [[1072., 769.], [1284., 784.], [1336., 719.]][index]
            );
            assert_eq!((1680. - x - right - 20.) / 2., [686., 792., 818.][index]);
            let [x, y, right, bottom] = theme.insets(724.);
            assert_eq!(
                [724. - x - right, 916. - y - bottom],
                [[700., 842.], [659., 842.], [700., 785.]][index]
            );
        }
    }
}
