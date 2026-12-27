use super::chrome::Chrome;
use super::layout::Rect;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use gpui::{AnyElement, App, Window, div, prelude::*};
use gpui::{Bounds, Corners, ObjectFit, RenderImage, canvas, point, size};
use std::sync::{Arc, OnceLock};
use yukon_theme::BrowserTheme;

impl Chrome<'_> {
    pub(crate) fn wallpaper_home(&self) -> bool {
        self.layout.browser_theme.is_some()
            && !self.window.profile_id.is_incognito()
            && self.window.kind != yukon_state::windows::WindowKind::Incognito
            && self.active.is_some_and(|tab| {
                tab.shows_new_tab()
                    && self.state.split_of(tab.id.as_str()).is_none()
                    && !self.shows_extension_new_tab_page(Some(tab))
                    && !super::page_overlays::shows_empty_card(self.state, tab)
            })
    }
}

pub(super) fn backdrop(c: &Chrome, theme: BrowserTheme, home: bool) -> AnyElement {
    let colors = theme.colors(c.p.dark);
    if home && theme != BrowserTheme::Carbon {
        return crate::ntp::home_backdrop(theme, c.p.dark);
    }
    let fill = if c.window.profile_id.is_incognito() {
        c.p.panel
    } else {
        hsla(colors.chrome)
    };
    div().absolute().inset_0().bg(fill).into_any_element()
}

pub(super) fn navigation(
    c: &Chrome,
    theme: BrowserTheme,
    home: bool,
    panel_shown: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rail = match theme {
        BrowserTheme::Lagoon => c
            .layout
            .sidebar
            .map(|_| crate::sidebar::lagoon::render(c, home, window, cx)),
        BrowserTheme::Canoe if panel_shown => None,
        _ => Some(crate::sidebar::theme_rails::render(c, home, window, cx)),
    };
    div()
        .absolute()
        .inset_0()
        .child(super::theme_toolbar::render(c, home, window, cx))
        .children(rail)
        .into_any_element()
}

fn water_texture(dark: bool, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
    static LAYERS: [OnceLock<Arc<RenderImage>>; 2] = [const { OnceLock::new() }; 2];
    let slot = &LAYERS[usize::from(dark)];
    if let Some(image) = slot.get() {
        return Some(image.clone());
    }
    let source = crate::ntp::wallpaper(BrowserTheme::Lagoon, dark).use_render_image(window, cx)?;
    let pixels = source.bgra8_bytes(0)?;
    let size = source.size(0);
    let (w, h) = (u32::from(size.width), u32::from(size.height));
    let source = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, &*pixels)?;
    Some(
        slot.get_or_init(|| {
            let small = image::imageops::thumbnail(&source, (w / 4).max(1), (h / 4).max(1));
            let soft = image::imageops::blur(&small, 0.68);
            Arc::new(RenderImage::new([image::Frame::new(soft)]))
        })
        .clone(),
    )
}

pub(crate) fn water_glass(c: &Chrome, rect: Rect, radius: f32) -> AnyElement {
    let dark = c.p.dark;
    let full = size(px(c.layout.width), px(c.layout.height));
    let sidebar = c.layout.sidebar == Some(rect);
    let [base, wash, light, rim] =
        yukon_theme::water_glass_colors(dark, sidebar).map(hsla);
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .bg(base)
        .child(
            canvas(
                move |_, window, cx| water_texture(dark, window, cx),
                move |frame, image, window, _| {
                    let Some(image) = image else { return };
                    let origin = point(frame.origin.x - px(rect.x), frame.origin.y - px(rect.y));
                    let painted =
                        ObjectFit::Cover.get_bounds(Bounds::new(origin, full), image.size(0));
                    if let Err(error) = window.paint_image(
                        frame,
                        painted,
                        Corners::all(px(radius)),
                        image,
                        0,
                        false,
                    ) {
                        log::warn!("cannot paint Lagoon glass: {error:#}");
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(div().absolute().inset_0().rounded(px(radius)).bg(wash))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .bg(light)
                .border_1()
                .border_color(rim),
        )
        .into_any_element()
}
