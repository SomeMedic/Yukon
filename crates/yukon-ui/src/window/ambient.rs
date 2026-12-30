use std::sync::Arc;

use gpui::{AnyElement, App, ElementId, SharedString, StyleRefinement, Window, div, prelude::*};
use yukon_state::model::PageEngine;
use yukon_state::tabs::SecurityState;
use yukon_theme::RgbaColor;

use crate::fieldkit::Origin;
use crate::host::UiHost;
use crate::primitives::{ambient, theme_bridge::hsla, tokens::duration};
use crate::sidebar::motion_clock;
use crate::window::{chrome::Chrome, layout::Rect, place_at::PlaceAt};

mod glow;
use glow::{Glow, Palette};

#[cfg(test)]
mod tests;

#[derive(Clone)]
struct Source {
    host: Arc<dyn UiHost>,
    origin: Origin,
    navigation: u64,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.navigation == other.navigation
            && self.origin.tab == other.origin.tab
            && self.origin.profile == other.origin.profile
            && self.origin.window == other.origin.window
            && Arc::ptr_eq(&self.host, &other.host)
    }
}

#[derive(Clone, PartialEq)]
struct Surround {
    source: Source,
    page: Rect,
    width: f32,
    height: f32,
    dark: bool,
    reduced: bool,
    fallback: Option<RgbaColor>,
    chromium: bool,
}

pub(super) fn layer(
    c: &Chrome,
    allowed: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let tab = c.active?;
    if !allowed
        || !window.is_visible()
        || !window.is_window_active()
        || c.look.high_contrast
        || c.layout.browser_theme.is_none()
        || c.window.kind != yukon_state::windows::WindowKind::Main
        || c.window.profile_id != tab.profile_id
        || c.window.id != tab.window_id
        || tab.is_incognito()
        || tab.live.peek
        || tab.live.discarded
        || tab.live.loading
        || tab.live.account.is_some()
        || tab.live.navigation.is_some()
        || tab.live.security == SecurityState::Dangerous
        || !tab.page.has_page()
        || !tab.url.starts_with("https://") && !tab.url.starts_with("http://")
        || !c.host.atmosphere(&tab.profile_id).ambient
        || tab.url.split_once("://").is_none_or(|(_, rest)| {
            rest.split(['/', '?', '#'])
                .next()
                .is_none_or(|host| host.is_empty() || host.contains('@'))
        })
        || c.host.curtain(&c.window.id).is_some()
        || c.host.private_lock(&c.window.id).is_some()
        || c.host.private_tab_locked(&tab.id)
    {
        return None;
    }
    let page = c.layout.page();
    let width = c.layout.width;
    let height = c.layout.height;
    if page.w <= 0.0 || page.h <= 0.0 || page.w >= width && page.h >= height {
        return None;
    }
    let chromium = yukon_state::engines::page_engine_of(c.state, tab) == PageEngine::Chromium;
    let fallback = yukon_state::adaptive_dark::page_tint(c.state, tab, c.look.app_dark(c.state));
    if !chromium && fallback.is_none() {
        return None;
    }
    let reduced = cx.reduce_motion();
    let key = format!(
        "ambient:{}:{}:{}:{}:{}:{}:{}",
        c.window.id,
        tab.profile_id,
        tab.profile_generation,
        tab.id,
        tab.page.nav_seq,
        reduced,
        chromium
    );
    let source = Source {
        host: c.host.clone(),
        origin: Origin {
            window: c.window.id.clone(),
            profile: tab.profile_id.clone(),
            tab: tab.id.clone(),
        },
        navigation: tab.page.nav_seq,
    };
    Some(
        ambient::isolated(
            ElementId::Name(SharedString::from(key)),
            StyleRefinement::default().absolute().inset_0(),
            Surround {
                source,
                page,
                width,
                height,
                dark: c.p.dark,
                reduced,
                fallback,
                chromium,
            },
            draw,
        )
        .into_any_element(),
    )
}

fn draw(props: &Surround, window: &mut Window, cx: &mut App) -> AnyElement {
    if !window.is_visible() || !window.is_window_active() {
        return gpui::Empty.into_any_element();
    }
    let fallback = [props.fallback.unwrap_or(RgbaColor::TRANSPARENT); 3];
    let colors = if props.chromium {
        let now = motion_clock::now();
        let glow = window.use_keyed_state("page-illumination", cx, |_, _| Glow::new(fallback));
        if glow.read(cx).ready(now) {
            if ambient::gesturing(window) {
                ambient::recheck(window.current_view(), duration::MEDIUM, window, cx);
            } else {
                glow.update(cx, |state, _| state.pending = true);
                let source = &props.source;
                let sample = source
                    .host
                    .sample_ambient(source.origin.clone(), source.navigation);
                let weak = glow.downgrade();
                let reduced = props.reduced;
                window
                    .spawn(cx, async move |cx| {
                        let result = sample.await.ok().flatten();
                        let _ = cx.update(|window, cx| {
                            let visible = window.is_visible() && window.is_window_active();
                            let _ = weak.update(cx, |state, cx| {
                                state.pending = false;
                                if visible {
                                    state.accept(result, fallback, reduced, motion_clock::now());
                                    cx.notify();
                                }
                            });
                        });
                    })
                    .detach();
            }
        }
        let state = glow.read(cx);
        let colors = state.colors(now);
        if let Some(after) = state.wake(now) {
            ambient::recheck(window.current_view(), after, window, cx);
        }
        colors
    } else {
        fallback
    };
    paint(props, colors)
}

pub(super) fn strips(page: Rect, width: f32, height: f32) -> [Rect; 4] {
    [
        Rect::new(0.0, 0.0, width, page.y),
        Rect::new(0.0, page.y, page.x, page.h),
        Rect::new(page.right(), page.y, width - page.right(), page.h),
        Rect::new(0.0, page.bottom(), width, height - page.bottom()),
    ]
}

fn paint(props: &Surround, colors: Palette) -> AnyElement {
    let [left, right, base] = colors.map(|color| glow::tint(color, props.dark));
    let edges = [
        (90.0, left, right),
        (180.0, left, base),
        (180.0, right, base),
        (90.0, base, base),
    ];
    let strips = strips(props.page, props.width, props.height);
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .children(
            strips
                .into_iter()
                .zip(edges)
                .filter(|(rect, _)| rect.w > 0.0 && rect.h > 0.0)
                .map(|(rect, (angle, from, to))| {
                    div().place_at(rect).bg(gpui::linear_gradient(
                        angle,
                        gpui::linear_color_stop(hsla(from), 0.0),
                        gpui::linear_color_stop(hsla(to), 1.0),
                    ))
                }),
        )
        .into_any_element()
}
