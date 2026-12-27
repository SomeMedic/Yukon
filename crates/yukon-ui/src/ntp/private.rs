use super::{NtpGeometry, home, wallpaper};
use crate::i18n::t;
use crate::icon_picker::symbols::SymbolWeight;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::{Icon, symbol_icon};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::opacity;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::page_overlays::Disclosure;
use crate::window::place_at::PlaceAt;
use gpui::{
    AnyElement, FontWeight, ObjectFit, div, img, linear_color_stop, linear_gradient, prelude::*,
};
use yukon_state::tabs::Tab;
use yukon_theme::{BrowserTheme, RgbaColor, layout::session_pages::*};

pub(super) fn geometry(theme: BrowserTheme, page: Rect) -> NtpGeometry {
    let metrics = PrivateLayout::of(theme);
    let width = page.w.max(0.);
    let height = page.h.max(0.);
    let inset = 24_f32.min(width * 0.05);
    let w = metrics.field.min(width - 2. * inset);
    let x = if theme == BrowserTheme::Lagoon {
        (width - w) / 2.
    } else {
        metrics.leading.min((width - w) / 2.)
    };
    let h = FIELD_HEIGHT.min(height);
    let last = (height
        - h
        - if theme == BrowserTheme::Canoe {
            90.
        } else {
            14.
        })
    .max(0.);
    let y = (metrics.bar_y + (height - 852.) * 0.5)
        .max(PRIVATE_HEADER + 62.)
        .min(last);
    let start = PRIVATE_HEADER.min(y);
    NtpGeometry {
        bar: Rect::new(page.x + x, page.y + y, w, h),
        mark: Rect::new(page.x + x, page.y + start, w, (y - start).max(0.)),
    }
}

fn background(theme: BrowserTheme, dark: bool, page: Rect) -> AnyElement {
    let y = if theme == BrowserTheme::Canoe {
        PRIVATE_HEADER
    } else {
        0.
    };
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(
            img(wallpaper(theme, dark))
                .absolute()
                .left_0()
                .top(px(y))
                .w(px(page.w))
                .h(px((page.h - y).max(0.)))
                .object_fit(ObjectFit::Cover),
        )
        .child(crate::wallpaper::layer(theme, dark, y, true))
        .when(theme == BrowserTheme::Lagoon, |d| {
            d.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .children(PRIVATE_WASH.windows(2).map(|pair| {
                        div().flex_1().h_full().bg(linear_gradient(
                            90.,
                            linear_color_stop(hsla(pair[0]), 0.),
                            linear_color_stop(hsla(pair[1]), 1.),
                        ))
                    })),
            )
        })
        .into_any_element()
}

pub(super) fn page(
    c: &Chrome,
    page: Rect,
    tab: &Tab,
    geometry: NtpGeometry,
    covered: bool,
) -> AnyElement {
    let theme = c.p.browser_theme;
    let palette = c.look.private_home_palette();
    let glass = theme == BrowserTheme::Lagoon;
    let paper = theme == BrowserTheme::Canoe;
    let metrics = PrivateLayout::of(theme);
    let bar = Rect::new(
        geometry.bar.x - page.x,
        geometry.bar.y - page.y,
        geometry.bar.w,
        geometry.bar.h,
    );
    let color = if glass {
        hsla(RgbaColor::WHITE)
    } else {
        palette.text
    };
    let accent = if c.look.high_contrast {
        color
    } else {
        hsla(private_accent(theme, palette.dark))
    };
    let wide = bar.w >= 515.;
    let title_size = metrics.heading.min((bar.w / 8.5).max(16.));
    let headline = t("Private Window");
    let height = geometry.mark.h;
    let show_blurb = height > if wide { 163. } else { 212. };
    let show_mask = show_blurb && height > if wide { 247. } else { 310. };
    let group = div()
        .id("ntp-incognito-heading")
        .debug_selector(|| "ntp-incognito-heading".into())
        .absolute()
        .left(px(bar.x)).top(px(geometry.mark.y - page.y))
        .w(px(bar.w)).h(px(height))
        .overflow_hidden().flex().flex_col().justify_end()
        .pb(px(if show_blurb { if glass { 26. } else { 24. } } else { 12. }))
        .text_color(color)
        .when(glass, |d| d.items_center().text_center())
        .when(!glass, |d| d.items_start())
        .when(show_mask, |d| d.child(
            div()
                .w(px(metrics.symbol * 1.92)).h(px(metrics.symbol + 8.))
                .flex_none()
                .flex()
                .items_center().justify_center()
                .mb(px(PRIVATE_SYMBOL_GAP))
                .child(symbol_icon("theatermasks", Icon::Incognito, metrics.symbol, accent)
                    .weight(SymbolWeight::Medium))
        ))
        .child(
            div().id("ntp-incognito-title")
                .debug_selector(|| "ntp-incognito-title".into())
                .a11y(Role::Heading, headline)
                .flex_none()
                .when(paper, |d| d.font_family("Georgia"))
                .child(home::tracked(
                    headline, title_size, private_tracking(theme, title_size),
                    if paper { FontWeight::BOLD } else if glass { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM },
                ))
        )
        .when(show_blurb, |d| d.child(
            div().debug_selector(|| "ntp-incognito-blurb".into())
                .mt(px(PRIVATE_SUMMARY_GAP)).w(px(bar.w.min(SUMMARY_WIDTH)))
                .flex_none().text_size(px(HINT)).line_height(px(PRIVATE_SUMMARY_LINE)).text_color(color.opacity(opacity::NEAR_OPAQUE))
                .child(t("Yukon clears your browsing history and site data when you close all private windows. Bookmarks and downloaded files stay on this device."))
        ));
    div()
        .id("new-tab-page")
        .debug_selector(|| "new-tab-page".into())
        .place_at(page)
        .overflow_hidden()
        .child(background(theme, palette.dark, page))
        .when(height > 40., |d| d.child(group))
        .child(crate::omnibox::view::hero_bar(c, bar, covered))
        .when(page.h - bar.bottom() >= if paper { 150. } else { 56. }, |d| d.child(
            div()
                .absolute().left(px(bar.x)).top(px(bar.bottom() + 22.)).w(px(bar.w))
                .child(Disclosure {
                    id: "private-help",
                    tab: tab.id.clone(),
                    label: "How private browsing works",
                    content: "Sites you visit and your network provider can still see your activity.",
                    color: accent,
                    center: glass,
                    info: true,
                })
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn private_new_tab_displays_only_session_content_in_the_six_styles(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::host::UiHost as _;
        use crate::mock::MockUiHost;
        use crate::tests::support::{Browser, settle};
        use yukon_state::settings::SettingsPatch;
        use yukon_state::windows::WindowKind;
        let browser =
            Browser::open_kind(cx, WindowKind::Incognito, MockUiHost::enable_browser_themes);
        cx.simulate_window_resize(
            browser.handle.into(),
            gpui::size(gpui::px(1360.), gpui::px(852.)),
        );
        let tab = browser
            .host
            .store()
            .dispatch(yukon_state::Action::NewTab {
                window: browser.window.clone(),
                tab: yukon_state::NewTab::default(),
            })
            .unwrap()
            .tab
            .unwrap();
        browser.activate_tab(cx, &tab);
        for (name, width) in [("lagoon", 600.), ("carbon", 552.), ("canoe", 552.)] {
            for appearance in ["light", "dark"] {
                browser.patch(
                    cx,
                    SettingsPatch::new()
                        .set("browserTheme", name)
                        .set("appearance", appearance),
                );
                settle(&browser, cx);
                let bar = browser.drawn(cx, "ntp-bar");
                assert_eq!(bar.size.width, gpui::px(width));
                assert_eq!(bar.size.height, gpui::px(FIELD_HEIGHT));
                assert!(browser.drawn(cx, "ntp-incognito-title").bottom() < bar.top());
                assert!(browser.drawn(cx, "ntp-incognito-blurb").bottom() <= bar.top());
                assert!(browser.drawn(cx, "private-badge").bottom() <= gpui::px(PRIVATE_HEADER));
                assert!(browser.bounds(cx, "ntp-link-0").is_none());
                assert!(browser.bounds(cx, "ntp-mark").is_none());
                assert!(browser.bounds(cx, "arc-hidden-incognito").is_none());
            }
        }
        browser.click(cx, "private-help");
        browser.redraw(cx);
        browser.drawn(cx, "private-help-body");
        browser.click(cx, "private-help");
        browser.redraw(cx);
        assert!(browser.bounds(cx, "private-help-body").is_none());
        assert!(browser.profile().is_incognito());
    }

    #[test]
    fn private_search_fits_the_reference_without_clipping_on_resize() {
        for (theme, expected) in [
            (BrowserTheme::Lagoon, Rect::new(380., 442., 600., 56.)),
            (BrowserTheme::Carbon, Rect::new(175., 439., 552., 56.)),
            (BrowserTheme::Canoe, Rect::new(124., 382., 552., 56.)),
        ] {
            assert_eq!(
                geometry(theme, Rect::new(0., 0., 1360., 852.)).bar,
                expected
            );
            for width in [0., 11., 330., 724., 1360.] {
                for height in [0., 45., 320., 750., 1080.] {
                    let page = Rect::new(10., 64., width, height);
                    let frame = geometry(theme, page);
                    assert!(frame.mark.bottom() <= frame.bar.y);
                    assert!(frame.bar.x >= page.x && frame.bar.right() <= page.right());
                    assert!(frame.bar.y >= page.y && frame.bar.bottom() <= page.bottom());
                }
            }
        }
    }
}
