use gpui::{AnyElement, FontWeight, SharedString, div, img, prelude::*};
use yukon_state::tabs::Tab;
use yukon_theme::{BrowserTheme, RgbaColor};

use super::home_clock::Clock;
use super::{NtpGeometry, extras, home_art, home_links, personalize, yukon_logo};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{self, space};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use yukon_theme::layout::home::*;

pub(crate) fn tracked(text: &str, size: f32, tracking: f32, weight: FontWeight) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .flex_none()
        .text_size(px(size))
        .font_weight(weight)
        .line_height(px(size * 1.12))
        .children(text.chars().enumerate().map(|(index, glyph)| {
            div()
                .flex_none()
                .when(index > 0, |item| item.ml(px(tracking)))
                .child(SharedString::from(glyph.to_string()))
        }))
}

pub(super) fn favorite_tile(side: f32, dark: bool) -> gpui::Div {
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .continuous_corners()
        .rounded(px(side * LAGOON_CORNER_RATIO))
        .bg(hsla(if dark {
            LAGOON_DARK_TILE
        } else {
            FAVORITE_LIGHT_TILE
        }))
}

pub(super) fn lagoon_tile(side: f32, dark: bool) -> gpui::Div {
    favorite_tile(side, dark)
        .border(px(0.8))
        .border_color(hsla(LAGOON_TILE_EDGE))
        .shadow(tokens::shadows(&LAGOON_TILE_SHADOW, dark))
}

fn title(c: &Chrome, frame: Rect) -> AnyElement {
    let theme = c.p.browser_theme;
    let lagoon = theme == BrowserTheme::Lagoon;
    let carbon = theme == BrowserTheme::Carbon;
    let (badge, size, tracking, gap, weight) = match theme {
        BrowserTheme::Lagoon => (
            LAGOON_BADGE,
            LAGOON_TITLE,
            LAGOON_TRACKING,
            13.0,
            FontWeight::SEMIBOLD,
        ),
        BrowserTheme::Carbon => (CARBON_BADGE, CARBON_TITLE, -0.5, 9.0, FontWeight::SEMIBOLD),
        BrowserTheme::Canoe => (
            CANOE_BADGE,
            CANOE_TITLE,
            CANOE_TRACKING,
            14.5,
            FontWeight::BOLD,
        ),
    };
    let scale = (frame.w / (badge + gap + size * 3.5))
        .min(frame.h / size)
        .min(1.0);
    let side = badge * scale;
    let logo = img(yukon_logo()).size(px(if lagoon { side * 0.9 } else { side }));
    let ink = if lagoon {
        hsla(RgbaColor::WHITE)
    } else if carbon {
        c.p.text.opacity(CARBON_MARK_ALPHA)
    } else {
        c.p.text
    };
    div()
        .id("ntp-mark")
        .debug_selector(|| "ntp-mark".into())
        .a11y_raw(Role::Heading, "Yukon")
        .absolute()
        .left(px(frame.x))
        .top(px(frame.y))
        .w(px(frame.w))
        .h(px(frame.h))
        .flex()
        .items_center()
        .gap(px(gap * scale))
        .text_color(ink)
        .when(lagoon, |row| {
            row.justify_center().pl(px(2. * LAGOON_TITLE_NUDGE * scale))
        })
        .when(theme == BrowserTheme::Canoe, |row| {
            row.font_family("Georgia")
        })
        .child(if lagoon {
            lagoon_tile(side, false).child(logo).into_any_element()
        } else {
            logo.flex_none().into_any_element()
        })
        .child(tracked("Yukon", size * scale, tracking * scale, weight))
        .into_any_element()
}

fn local(rect: Rect, page: Rect) -> Rect {
    Rect::new(rect.x - page.x, rect.y - page.y, rect.w, rect.h)
}

pub(super) fn page(
    c: &Chrome,
    page: Rect,
    tab: &Tab,
    geometry: NtpGeometry,
    covered: bool,
) -> AnyElement {
    let theme = c.p.browser_theme;
    let bar = local(geometry.bar, page);
    let head = local(geometry.mark, page);
    let carbon = theme == BrowserTheme::Carbon;
    let below = (page.h - bar.bottom()).max(0.0);
    div()
        .id("new-tab-page")
        .debug_selector(|| "new-tab-page".into())
        .absolute()
        .left(px(page.x))
        .top(px(page.y))
        .w(px(page.w))
        .h(px(page.h))
        .child(crate::onboarding::tour::probe(
            c.window.id.clone(),
            crate::onboarding::tour::Anchor::Page,
        ))
        .when(
            (carbon || !c.wallpaper_home())
                && !crate::sidebar::search_tabs::is_open(c.window.id.as_str()),
            |root| root.child(home_art::home_backdrop(theme, c.p.dark)),
        )
        .when(carbon, |root| {
            root.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(CARBON_RADIUS))
                    .border_1()
                    .border_color(c.p.text.opacity(CARBON_EDGE_ALPHA)),
            )
            .when(head.h > space::XL, |body| {
                body.child(Clock {
                    p: *c.p,
                    language: c.state.settings.language,
                    frame: head,
                })
            })
            .when(below >= 105.0 && page.w >= 214.0, |body| {
                body.child(title(
                    c,
                    Rect::new(
                        CARBON_INSET,
                        page.h - CARBON_INSET - CARBON_BADGE,
                        156.0,
                        CARBON_BADGE,
                    ),
                ))
            })
        })
        .when(!carbon && head.h > space::XL, |root| {
            root.child(title(c, head))
        })
        .when(below >= 48.0 && bar.w >= 72.0, |root| {
            root.child(home_links::render(c, tab, bar, below))
        })
        .child(crate::omnibox::view::hero_bar(c, bar, covered))
        .when(
            !tab.is_incognito() && c.window.kind == yukon_state::windows::WindowKind::Main,
            |root| root.child(crate::fieldkit::HomeTools::new(c, tab, page)),
        )
        .child(extras::NtpExtrasLayer::new(
            c,
            page,
            bar,
            personalize::PersonalizeCorner::new(c, page.w).into_any_element(),
        ))
        .into_any_element()
}
