use std::sync::Arc;

use crate::look::Palette;
use crate::primitives::favicon::{
    Favicon, FaviconInker, favicon_tone, render_favicon, white_glyph,
};
use crate::primitives::site_icons::SiteIcon;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use gpui::{AnyElement, div, prelude::*};
use yukon_theme::RgbaColor;
use yukon_theme::layout::home::{FAVORITE_LIGHT_TILE, LAGOON_CORNER_RATIO};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mark {
    Standard,
    Silhouette,
    Tall,
    Vivid,
}

impl Mark {
    pub(crate) fn for_icon(icon: &Favicon) -> Self {
        match icon {
            Favicon::Site(SiteIcon::Github) => Self::Silhouette,
            Favicon::Site(SiteIcon::Figma | SiteIcon::Linear) => Self::Tall,
            Favicon::Site(SiteIcon::Spotify) => Self::Vivid,
            Favicon::Template {
                inker: FaviconInker::DarkClassic(_),
                ..
            } => Self::Silhouette,
            Favicon::Template {
                inker: FaviconInker::Light(_),
                ..
            } => Self::Vivid,
            Favicon::Image(image) => Self::from_raster(image).unwrap_or(Self::Standard),
            _ => Self::Standard,
        }
    }

    fn from_raster(image: &gpui::RenderImage) -> Option<Self> {
        if image.is_half_float() {
            return None;
        }
        let pixels = image.as_bytes(0)?;
        let size = image.size(0);
        let (w, h) = (size.width.0 as usize, size.height.0 as usize);
        if w == 0 || h == 0 || pixels.get(3).is_none_or(|a| *a >= 128) {
            return None;
        }
        let tone = favicon_tone(image)?;
        if tone.bright.contrast_ratio(RgbaColor::BLACK) < 2.5
            && tone.bright.distance(tone.deep) < 0.18
        {
            return Some(Self::Silhouette);
        }
        if tone.deep.contrast_ratio(RgbaColor::WHITE) < 1.5 {
            return Some(Self::Vivid);
        }
        if tone.bright.contrast_ratio(RgbaColor::WHITE) >= 3. {
            return None;
        }

        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        for y in (0..h).step_by(h.div_ceil(16)) {
            for x in (0..w).step_by(w.div_ceil(16)) {
                if pixels[(y * w + x) * 4 + 3] >= 128 {
                    left = left.min(x);
                    right = right.max(x + 1);
                    top = top.min(y);
                    bottom = bottom.max(y + 1);
                }
            }
        }
        let width = right.checked_sub(left)? as f32;
        let height = bottom.checked_sub(top)? as f32;
        if width < 0.8 * height {
            Some(Self::Tall)
        } else if height >= 0.85 * width && tone.bright.luminance() < 0.85 {
            Some(Self::Vivid)
        } else {
            None
        }
    }

    pub(crate) fn silhouette(
        self,
        resolved: &Favicon,
        side: f32,
        p: &Palette,
    ) -> Option<AnyElement> {
        if self != Self::Silhouette {
            return None;
        }
        match resolved {
            Favicon::Template {
                inker: FaviconInker::DarkClassic(image),
                ..
            } => Some(render_favicon(&Favicon::Image(Arc::clone(image)), side, p)),
            Favicon::Site(_) => Some(render_favicon(
                resolved,
                side,
                &Palette { dark: true, ..*p },
            )),
            _ => white_glyph(resolved, side),
        }
    }
}

pub(crate) fn visible_mark(
    icon: &Favicon,
    side: f32,
    p: &Palette,
    dark_surface: bool,
) -> Option<AnyElement> {
    if !dark_surface {
        return None;
    }
    let mark = Mark::for_icon(icon);
    if mark == Mark::Tall {
        let light = Palette { dark: false, ..*p };
        return Some(
            div()
                .size(px(side))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(FAVORITE_LIGHT_TILE))
                .rounded(px(side * LAGOON_CORNER_RATIO))
                .child(render_favicon(icon, side * 0.94, &light))
                .into_any_element(),
        );
    }
    mark.silhouette(icon, side, p)
}

#[cfg(test)]
#[test]
fn compact_tabs_only_lift_dark_marks_on_dark_surfaces() {
    let state = crate::mock::fresh_state();
    for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
        let p = crate::look::Look::new(&state, "missing", appearance).p;
        for (site, lifted) in [
            (SiteIcon::Github, true),
            (SiteIcon::Figma, true),
            (SiteIcon::Spotify, false),
        ] {
            let face = Favicon::Site(site);
            assert!(visible_mark(&face, 18., &p, false).is_none());
            assert_eq!(visible_mark(&face, 18., &p, true).is_some(), lifted);
        }
    }
}
