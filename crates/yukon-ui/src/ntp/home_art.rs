mod motion;

pub(crate) use motion::wallpaper_motion;

use std::sync::{Arc, OnceLock};

use gpui::{
    AnyElement, Image, ImageFormat, ObjectFit, div, img, linear_color_stop, linear_gradient,
    prelude::*, relative,
};
use yukon_theme::{BrowserTheme, RgbaColor};

use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use yukon_theme::layout::home::CARBON_RADIUS;

fn png(slot: &'static OnceLock<Arc<Image>>, bytes: &'static [u8]) -> Arc<Image> {
    Arc::clone(slot.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))))
}

pub fn yukon_logo() -> Arc<Image> {
    static MARK: OnceLock<Arc<Image>> = OnceLock::new();
    png(&MARK, include_bytes!("../../assets/themes/mark.png"))
}

pub fn wallpaper(theme: BrowserTheme, dark: bool) -> Arc<Image> {
    static WALLS: [OnceLock<Arc<Image>>; 6] = [const { OnceLock::new() }; 6];
    let (index, data): (usize, &[u8]) = match (theme, dark) {
        (BrowserTheme::Lagoon, false) => (0, include_bytes!("../../assets/themes/tide.png")),
        (BrowserTheme::Lagoon, true) => (1, include_bytes!("../../assets/themes/twilight.png")),
        (BrowserTheme::Carbon, false) => (2, include_bytes!("../../assets/themes/silk.png")),
        (BrowserTheme::Carbon, true) => (3, include_bytes!("../../assets/themes/ink.png")),
        (BrowserTheme::Canoe, false) => (4, include_bytes!("../../assets/themes/paddle.png")),
        (BrowserTheme::Canoe, true) => (5, include_bytes!("../../assets/themes/nocturne.png")),
    };
    png(&WALLS[index], data)
}

fn shade(vertical: bool, stops: [f32; 4]) -> gpui::Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .when(vertical, |layer| layer.flex_col())
        .children(stops.windows(2).map(|pair| {
            div()
                .flex_1()
                .when(vertical, |band| band.w_full())
                .when(!vertical, |band| band.h_full())
                .bg(linear_gradient(
                    if vertical { 180.0 } else { 90.0 },
                    linear_color_stop(hsla(RgbaColor::black(pair[0])), 0.0),
                    linear_color_stop(hsla(RgbaColor::black(pair[1])), 1.0),
                ))
        }))
}

pub fn home_backdrop(theme: BrowserTheme, dark: bool) -> AnyElement {
    let carbon = theme == BrowserTheme::Carbon;
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(
            img(wallpaper(theme, dark))
                .absolute()
                .top_0()
                .left_0()
                .w(relative(1.0))
                .h(relative(1.0))
                .object_fit(ObjectFit::Cover)
                .when(carbon, |art| art.rounded(px(CARBON_RADIUS))),
        )
        .child(crate::wallpaper::layer(theme, dark, 0., false))
        .when(theme == BrowserTheme::Lagoon, |layer| {
            layer
                .child(shade(
                    false,
                    [if dark { 0.13 } else { 0.41 }, 0.13, 0.12, 0.09],
                ))
                .child(shade(true, [0.23, 0.0, 0.15, 0.0]))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpapers_are_distinct_cached_pngs() {
        let mut ids = std::collections::HashSet::new();
        for theme in BrowserTheme::ALL {
            for dark in [false, true] {
                let image = wallpaper(theme, dark);
                assert_eq!(image.format(), ImageFormat::Png);
                assert!(image.bytes().starts_with(b"\x89PNG\r\n\x1a\n"));
                assert!(ids.insert(Arc::as_ptr(&image)));
                assert!(Arc::ptr_eq(&image, &wallpaper(theme, dark)));
            }
        }
    }
}
