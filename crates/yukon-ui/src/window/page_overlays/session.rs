use super::{Chrome, Icon, Msg, PlaceAt, PushButton, Rect, SymbolWeight, TabId, icon, pane_corners, px};
use crate::i18n::{t, tf};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::symbol_icon;
use crate::primitives::presence::{self, Presence};
use crate::primitives::tokens::{opacity, space};
use crate::sidebar::motion_clock;
use gpui::{AnyElement, App, FontWeight, Hsla, SharedString, Window, div, prelude::*};
use yukon_theme::BrowserTheme;
use yukon_theme::layout::CANOE_PAGE_EDGE_ALPHA;
use yukon_theme::layout::session_pages::*;

const HEADING_GAP: f32 = 29.;
const CONTROLS_GAP: f32 = 27.;
const DETAILS_GAP: f32 = 23.;

#[derive(IntoElement)]
pub(crate) struct Disclosure {
    pub id: &'static str,
    pub tab: TabId,
    pub label: &'static str,
    pub content: &'static str,
    pub color: Hsla,
    pub center: bool,
    pub info: bool,
}

impl RenderOnce for Disclosure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let expanded = window.use_keyed_state(
            SharedString::from(format!("{}:{}", id, self.tab)),
            cx,
            |_, _| (false, Presence::<()>::default()),
        );
        let now = motion_clock::now();
        let still = cx.reduce_motion() || !window.is_visible();
        let (open, shown, moving) = expanded.update(cx, |(open, track), _| {
            (*open, track.amount(*open, now, still), track.running(now))
        });
        if moving {
            window.request_animation_frame();
        }
        let glyph = if open {
            Icon::ChevronDown
        } else if self.info {
            Icon::Info
        } else {
            Icon::ChevronRight
        };
        let label = t(self.label);
        let ink = self.color;
        let button = PushButton::surface(id, label, move |_, window, cx| {
            expanded.update(cx, |(value, _), _| *value = !*value);
            window.refresh();
        })
        .debug_selector(move || id.into())
        .flex()
        .items_center()
        .gap(px(if self.info {
            space::M
        } else {
            (space::M + space::S) / 2.
        }))
        .text_color(ink)
        .text_size(px(LINK))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .child(icon(glyph, if self.info { 15. } else { 11. }, ink))
        .child(label)
        .map(|button| PushButton::label_feedback(button, ink, ink.opacity(opacity::STRONG)));
        div()
            .flex()
            .flex_col()
            .w_full()
            .when(self.center, |d| d.items_center().text_center())
            .when(!self.center, |d| d.items_start())
            .child(button)
            .when(open || moving, |d| {
                let copy = div()
                    .mt(px(space::ML * shown))
                    .opacity(shown)
                    .text_size(px(LINK))
                    .text_color(ink)
                    .child(t(self.content));
                if open {
                    d.child(
                        div()
                            .debug_selector(move || format!("{id}-body"))
                            .child(copy),
                    )
                } else {
                    d.child(presence::inert(copy))
                }
            })
    }
}

fn action(
    c: &Chrome,
    id: &'static str,
    title: &'static str,
    glyph: Icon,
    primary: bool,
    msg: Msg,
) -> AnyElement {
    let p = c.p;
    let fill = if primary { p.accent } else { p.panel };
    let ink = if primary { p.on_accent } else { p.text };
    let radius = action_radius(p.browser_theme);
    let label = t(title);
    PushButton::surface(id, label, c.emit.click(msg))
        .debug_selector(move || id.into())
        .h(px(ACTION_HEIGHT))
        .px(px(ACTION_INSET))
        .rounded(px(radius))
        .flex()
        .items_center()
        .gap(px(space::M))
        .cursor_pointer()
        .text_size(px(LINK))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(icon(glyph, LINK, ink).weight(SymbolWeight::Semibold))
        .child(label)
        .map(|target| {
            PushButton::plate_feedback(
                target,
                fill,
                fill.blend(ink.opacity(opacity::WASH)),
                fill.blend(ink.opacity(opacity::TINT_WASH)),
                (!primary).then_some(if p.browser_theme == BrowserTheme::Canoe {
                    p.text.opacity(CANOE_PAGE_EDGE_ALPHA)
                } else {
                    p.divider
                }),
            )
        })
}

pub(super) fn offline(c: &Chrome, page: Rect, tab: &TabId, url: &str) -> AnyElement {
    let p = c.p;
    let host = crate::content::toolbar::page_host_label(url);
    let theme = p.browser_theme;
    let text = tf(
        "Couldn’t open {host}. Check your connection and try again.",
        &[("host", &host)],
    );
    let heading = t("No internet connection");
    let heading_size = offline_heading(theme).min((page.w / 13.).max(19.));
    let weight = match theme {
        BrowserTheme::Carbon => FontWeight::MEDIUM,
        _ => FontWeight::BOLD,
    };
    let title = if page.w >= 40. + heading.chars().count() as f32 * heading_size * 0.65 {
        crate::ntp::tracked(
            heading,
            heading_size,
            offline_tracking(theme, heading_size),
            weight,
        )
    } else {
        div()
            .max_w_full()
            .text_size(px(heading_size))
            .line_height(px(heading_size * 1.2))
            .font_weight(weight)
            .child(heading)
    };
    let controls = div()
        .mt(px(CONTROLS_GAP))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(ACTION_GAP))
        .child(action(
            c,
            "offline-downloads",
            "Go to Downloads",
            Icon::ArrowDownCircle,
            false,
            Msg::command("downloads"),
        ))
        .child(action(
            c,
            "offline-reload",
            "Reload",
            Icon::Reload,
            true,
            Msg::Reload {
                tab: tab.clone(),
                hard: false,
            },
        ));
    let body = div()
        .min_h(px(page.h))
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_center()
        .pt(px(space::XL))
        .pb(px(space::XL + 2. * OFFLINE_RISE))
        .px(px(space::XXL))
        .child(
            symbol_icon("wifi.slash", Icon::IcloudSlash, OFFLINE_ICON, p.accent)
                .weight(SymbolWeight::Medium),
        )
        .child(
            div()
                .id("offline-heading")
                .a11y(Role::Heading, heading)
                .mt(px(HEADING_GAP))
                .when(theme == BrowserTheme::Canoe, |d| d.font_family("Georgia"))
                .text_color(p.text)
                .child(title),
        )
        .child(
            div()
                .mt(px(space::ML))
                .max_w_full()
                .text_color(p.text_secondary)
                .text_size(px(OFFLINE_TEXT))
                .child(text),
        )
        .child(controls)
        .child(div().mt(px(DETAILS_GAP)).w_full().child(Disclosure {
            id: "offline-details",
            tab: tab.clone(),
            label: "Details",
            content: "ERR_INTERNET_DISCONNECTED",
            color: p.text_secondary,
            center: true,
            info: false,
        }));
    let frame = pane_corners(
        div()
            .place_at(page)
            .bg(p.browser_surface())
            .overflow_hidden(),
        c,
    )
    .debug_selector(|| "offline-page".into())
    .when(theme == BrowserTheme::Canoe, |frame| {
        frame.child(pane_corners(
            div()
                .absolute()
                .inset_0()
                .border_1()
                .border_color(p.text.opacity(CANOE_PAGE_EDGE_ALPHA)),
            c,
        ))
    })
    .child(
        div()
            .id(SharedString::from(format!("offline-scroll:{tab}")))
            .size_full()
            .overflow_y_scroll()
            .occlude()
            .child(body),
    );
    crate::content::web_slot::page_hole_shell(frame, c.layout.page_corner_radius())
        .into_any_element()
}

#[cfg(test)]
#[test]
fn offline_title_requires_the_matching_failure_and_no_superseding_overlay() {
    use super::{OfflineDocument, PageGone, PageOverlay};
    use yukon_state::{ProfileId, WindowId, tabs::Tab};
    let tab = Tab::new(
        TabId::new("tab"),
        WindowId::new("window"),
        ProfileId::default_profile(),
        "https://example.org/page",
        0,
    );
    let failure = |url: &str| PageOverlay {
        offline: Some(OfflineDocument {
            engine: 1,
            url: url.into(),
        }),
        ..Default::default()
    };
    let overlay = failure(&tab.url);
    assert!(overlay.offline_for(&tab));
    assert!(!failure("https://example.org/other").offline_for(&tab));
    assert!(
        !PageOverlay {
            gone: Some(PageGone::Crashed),
            ..overlay.clone()
        }
        .offline_for(&tab)
    );
    assert!(
        !PageOverlay {
            unresponsive: true,
            ..overlay.clone()
        }
        .offline_for(&tab)
    );
    assert!(
        !PageOverlay {
            handoff: Some(Default::default()),
            ..overlay
        }
        .offline_for(&tab)
    );
    let blank = Tab {
        url: String::new(),
        ..tab
    };
    assert!(!failure("").offline_for(&blank));
}

#[cfg(all(test, target_os = "macos"))]
#[gpui::test]
fn offline_card_uses_the_failed_tab_and_never_covers_an_unrelated_address(
    cx: &mut gpui::TestAppContext,
) {
    use super::{OfflineDocument, PageOverlay};
    use crate::mock::HostCall;
    use crate::tests::support::{Browser, settle};
    use yukon_state::settings::SettingsPatch;
    let browser = Browser::open_themed(cx);
    let tab = browser.active();
    let source = browser.state().tab(tab.as_str()).unwrap().url.clone();
    let show = |url: &str| {
        browser.host.set_page_overlay(
            tab.clone(),
            PageOverlay {
                offline: Some(OfflineDocument {
                    engine: 1,
                    url: url.into(),
                }),
                ..Default::default()
            },
        )
    };
    show("https://example.com/mismatch");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "offline-page").is_none());
    show(&source);
    for name in ["lagoon", "carbon", "canoe"] {
        for appearance in ["light", "dark"] {
            browser.patch(
                cx,
                SettingsPatch::new()
                    .set("browserTheme", name)
                    .set("appearance", appearance),
            );
            settle(&browser, cx);
            let page = browser.drawn(cx, "offline-page");
            for selector in ["offline-reload", "offline-downloads", "offline-details"] {
                let control = browser.drawn(cx, selector);
                assert_eq!(page.intersect(&control), control);
            }
        }
    }
    browser.click(cx, "offline-details");
    browser.redraw(cx);
    browser.drawn(cx, "offline-details-body");
    browser.click(cx, "offline-reload");
    assert!(browser.host.take_calls().iter().any(|call| matches!(
        call, HostCall::Reload {tab: source, hard: false} if source == &tab
    )));
    browser.host.set_page_overlay(tab, PageOverlay::default());
    browser.redraw(cx);
    assert!(browser.bounds(cx, "offline-page").is_none());
}
