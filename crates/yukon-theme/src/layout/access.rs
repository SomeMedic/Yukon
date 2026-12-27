pub mod profiles {
    use crate::BrowserTheme;

    pub const WIDTH: f32 = 320.;
    pub const AVATAR: f32 = 39.;
    pub const INSET: f32 = 14.;
    pub const PAD: f32 = 21.;
    pub const ROW: f32 = 64.;
    pub const HEADING: f32 = 22.;
    pub const TITLE_HEIGHT: f32 = 45.;
    pub const FOOTER_HEIGHT: f32 = 29.;
    pub const GAP: f32 = 25.;

    pub const ROW_GAP: f32 = 14.;
    pub const ROW_PAD: f32 = 11.;
    pub const DETAIL_GAP: f32 = 3.;
    pub const TITLE_BOTTOM: f32 = 18.;
    pub const FOOTER_GAP: f32 = 13.;

    pub const fn row_radius(theme: BrowserTheme) -> f32 {
        match theme {
            BrowserTheme::Lagoon => 14.,
            BrowserTheme::Carbon => 7.,
            BrowserTheme::Canoe => 11.,
        }
    }

    pub const fn private_avatar_opacity(dark: bool) -> f32 {
        if dark { 0.075 } else { 0.046 }
    }
}

pub mod permissions {
    pub const TOP: f32 = 7.;
    pub const ROW_GAP: f32 = 14.;
    pub const LABEL: f32 = 14.5;
    pub const LINE: f32 = 18.;
    pub const ICON: f32 = 15.;
}
