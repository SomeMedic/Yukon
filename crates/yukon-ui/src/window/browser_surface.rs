use super::chrome::Chrome;
use super::layout::Rect;
use super::place_at::PlaceAt;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use gpui::{AnyElement, App, Window, div, prelude::*};
use gpui::{Bounds, Corners, ObjectFit, RenderImage, canvas, point, size};
use std::sync::{Arc, OnceLock};
use yukon_theme::BrowserTheme;

impl Chrome<'_> {
    pub(crate) fn lagoon_site_tint(&self) -> Option<[yukon_theme::RgbaColor; 2]> {
        let tab = self.active.filter(|tab| {
            (tab.url.starts_with("https://") || tab.url.starts_with("http://"))
                && !crate::sidebar::search_tabs::is_open(self.window.id.as_str())
        })?;
        let tint =
            yukon_state::adaptive_dark::page_tint(self.state, tab, self.look.app_dark(self.state));
        Some(yukon_theme::lagoon_page_tint(tint))
    }

    pub(crate) fn canoe_page_edge(&self) -> gpui::Div {
        let color = BrowserTheme::Canoe
            .colors(self.p.dark)
            .text
            .with_alpha(yukon_theme::layout::CANOE_PAGE_EDGE_ALPHA);
        div()
            .place_at(self.layout.page())
            .rounded(px(self.layout.page_corner_radius()))
            .continuous_corners()
            .border_1()
            .border_color(hsla(color))
    }

    pub(crate) fn private_home(&self) -> bool {
        self.layout.browser_theme.is_some()
            && self.window.kind == yukon_state::windows::WindowKind::Incognito
            && !crate::sidebar::search_tabs::is_open(self.window.id.as_str())
            && self.active.is_some_and(|tab| {
                tab.shows_new_tab()
                    && !self.shows_extension_new_tab_page(Some(tab))
                    && !super::page_overlays::shows_empty_card(self.state, tab)
                    && self.state.split_of(tab.id.as_str()).is_none()
            })
    }

    pub(crate) fn wallpaper_home(&self) -> bool {
        self.layout.browser_theme.is_some()
            && !crate::sidebar::search_tabs::is_open(self.window.id.as_str())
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
    if theme == BrowserTheme::Lagoon
        && c.p.glass
        && crate::look::glass_permitted()
        && !c.look.high_contrast
        && !c.window.profile_id.is_incognito()
        && !c.private_home()
    {
        let dark = c.p.dark;
        let web = c.lagoon_site_tint();
        let background = match web {
            Some(stops) => {
                let [top, bottom] = stops.map(hsla);
                gpui::linear_gradient(
                    162.,
                    gpui::linear_color_stop(top, 0.),
                    gpui::linear_color_stop(bottom, 1.),
                )
            }
            None => gpui::Background::from(hsla(colors.chrome)),
        };
        let wash = match (web.is_some(), dark) {
            (true, false) => 0.61,
            (true, true) => 0.68,
            (false, false) => 0.77,
            (false, true) => 0.54,
        };
        return div()
            .absolute()
            .inset_0()
            .bg(background)
            .when(web.is_none(), |root| {
                root.child(
                    canvas(
                        move |_, window, cx| water_texture(dark, true, window, cx),
                        move |frame, image, window, _| {
                            let Some(image) = image else { return };
                            let painted = ObjectFit::Cover.get_bounds(frame, image.size(0));
                            if let Err(error) = window.paint_image(
                                frame,
                                painted,
                                Corners::all(px(0.)),
                                image,
                                0,
                                false,
                            ) {
                                log::warn!("cannot paint Lagoon backdrop: {error:#}");
                            }
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(hsla(colors.surface.with_alpha(wash))),
            )
            .into_any_element();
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
    tools: Option<&crate::fieldkit::ToolMount>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if c.private_home() {
        let palette = c.look.private_home_palette();
        let private = Chrome {
            drag_source: Default::default(),
            memo: c.memo.clone(),
            p: &palette,
            ..*c
        };
        return div()
            .absolute()
            .inset_0()
            .child(super::theme_toolbar::private_header(&private))
            .when(theme == BrowserTheme::Canoe, |root| {
                root.child(crate::sidebar::theme_rails::render(
                    &private,
                    true,
                    panel_shown,
                    window,
                    cx,
                ))
            })
            .into_any_element();
    }
    let rail = match theme {
        BrowserTheme::Lagoon => c
            .layout
            .sidebar
            .map(|_| crate::sidebar::lagoon::render(c, home, window, cx)),
        _ => Some(crate::sidebar::theme_rails::render(
            c,
            home,
            panel_shown,
            window,
            cx,
        )),
    };
    div()
        .absolute()
        .inset_0()
        .when(
            theme == BrowserTheme::Canoe
                && !home
                && !crate::sidebar::search_tabs::is_open(c.window.id.as_str()),
            |root| root.child(c.canoe_page_edge()),
        )
        .child(super::theme_toolbar::render(c, home, tools, cx))
        .children(rail)
        .into_any_element()
}

fn water_texture(
    dark: bool,
    diffuse: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    if !diffuse && let Some(image) = crate::wallpaper::lagoon_glass(dark, cx) {
        return Some(image);
    }
    static LAYERS: [OnceLock<Arc<RenderImage>>; 4] = [const { OnceLock::new() }; 4];
    let slot = &LAYERS[usize::from(dark) + 2 * usize::from(diffuse)];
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
            let width = if diffuse { 48 } else { (w / 4).max(1) };
            let height = (h * width / w.max(1)).max(1);
            let small = image::imageops::thumbnail(&source, width, height);
            let soft = image::imageops::blur(&small, if diffuse { 2.4 } else { 0.68 });
            Arc::new(RenderImage::new([image::Frame::new(soft)]))
        })
        .clone(),
    )
}

pub(crate) fn water_glass(c: &Chrome, rect: Rect, radius: f32) -> AnyElement {
    let dark = c.p.dark;
    let full = size(px(c.layout.width), px(c.layout.height));
    let sidebar = c.layout.sidebar == Some(rect);
    let [base, wash, light, rim] = yukon_theme::water_glass_colors(dark, sidebar).map(hsla);
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .bg(base)
        .child(
            canvas(
                move |_, window, cx| water_texture(dark, false, window, cx),
                move |frame, image, window, cx| {
                    let Some(image) = image else { return };
                    let origin = point(frame.origin.x - px(rect.x), frame.origin.y - px(rect.y));
                    let painted = crate::wallpaper::fit::bounds(
                        Bounds::new(origin, full),
                        image.size(0),
                        crate::wallpaper::custom_lagoon(dark, cx),
                    );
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
