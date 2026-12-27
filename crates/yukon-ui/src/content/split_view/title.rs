use super::*;
use crate::content::pane_drag::PaneDragSource;
use crate::content::toolbar::{
    PaneBadges, PaneControlLook, PaneOverflow, ink_for, pane_controls, pane_owns_incognito,
};
use crate::msg::MenuTarget;
use crate::primitives::favicon::render_favicon;
use crate::primitives::tokens::radius;
use crate::window::chrome::tab_title;
use crate::window::layout::ChromeLayout;
use gpui::FontWeight;
use yukon_state::omnibox::url::host_of;
use yukon_theme::layout::tabs;

pub(crate) fn pane_body(layout: &ChromeLayout, rect: Rect) -> Rect {
    if layout.browser_theme.is_none() {
        return rect;
    }
    let header = tabs::header_height(rect.h);
    if header == 0. {
        return rect;
    }
    let rim = FOCUS_RING_WIDTH
        .min(rect.w.max(0.) / 2.)
        .min((rect.h - header - tabs::MIN_BODY).max(0.));
    Rect::new(
        rect.x + rim,
        rect.y + header,
        (rect.w - 2. * rim).max(0.),
        rect.h - header - rim,
    )
}

pub(super) fn frame(
    c: &Chrome,
    id: &TabId,
    rect: Rect,
    radius: f32,
    content: AnyElement,
) -> AnyElement {
    let body = pane_body(c.layout, rect);
    let title_h = body.y - rect.y;
    let rim = body.x - rect.x;
    if title_h <= 0. {
        return content;
    }
    let Some(tab) = c.state.tab(id.as_str()) else {
        return content;
    };
    let p = c.p;
    let active = c.is_active(id);
    let leading = rect.x < 0.5 && rect.y < 0.5;
    let badges = PaneBadges::new(tab, pane_owns_incognito(c, Some(tab), leading));
    let left = if rect.w >= 340. { 19. } else { space::S };
    let icon_size = 17.;
    let square = ((rect.w - 2. * left - badges.width()) / 2.).clamp(0., 28.);
    let controls = PaneControlLook {
        ink: ink_for(c, None),
        square,
        radius: radius::toolbar(),
        ids: ["split-title-expand", "split-title-close"],
        source: PaneDragSource::Title,
        overflow: PaneOverflow::default(),
        badges,
    };
    let key = id.clone();
    let body_id = id.clone();
    let context = id.clone();
    let emit = c.emit.clone();
    let host = host_of(&tab.url);
    let free = rect.w - badges.width() - 2. * square - 2. * left;
    let title = div()
        .id("pane-title")
        .debug_selector(move || format!("split-title:{key}"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(title_h))
        .flex()
        .items_center()
        .overflow_hidden()
        .pl(px(left))
        .pr(px((left - 6.).max(0.)))
        .rounded_t(px(radius))
        .continuous_corners()
        .bg(if active { p.row_selected } else { p.panel })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            emit.send(
                Msg::Menu(Some((
                    MenuTarget::SplitPane(context.clone()),
                    event.position,
                ))),
                window,
                cx,
            );
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(if free > 220. { 15. } else { space::XS }))
                .overflow_hidden()
                .when(free > 76., |row| {
                    row.child(div().flex_none().size(px(icon_size)).child(render_favicon(
                        &c.favicon(tab),
                        icon_size,
                        p,
                    )))
                })
                .child(
                    div()
                        .min_w_0()
                        .flex_shrink(1.)
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(tabs::DOMAIN))
                        .text_color(p.text)
                        .child(tab_title(tab)),
                )
                .when(free > 260. && !host.is_empty(), |row| {
                    row.child(
                        div()
                            .min_w_0()
                            .max_w(px(free * 0.45))
                            .truncate()
                            .text_size(px(tabs::PANE_DOMAIN))
                            .text_color(p.text_secondary)
                            .child(host),
                    )
                }),
        )
        .children(pane_controls(c, tab, controls));
    div()
        .size_full()
        .relative()
        .rounded(px(radius))
        .continuous_corners()
        .bg(p.panel)
        .child(
            div()
                .absolute()
                .left(px(rim))
                .right(px(rim))
                .bottom(px(rim))
                .top(px(title_h))
                .debug_selector(move || format!("split-body:{body_id}"))
                .child(content),
        )
        .child(title)
        .when(!active, |pane| {
            pane.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
                    .continuous_corners()
                    .border_1()
                    .border_color(p.divider),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::layout::{LayoutInput, chrome_layout};
    use yukon_state::model::EffectiveLayout;
    use yukon_theme::BrowserTheme;

    #[test]
    fn headers_share_one_coordinate_system_with_chromium_in_all_pane_sizes() {
        for theme in BrowserTheme::ALL {
            let mut layout = chrome_layout(LayoutInput {
                width: 1680.,
                height: 936.,
                ..LayoutInput::for_tests(EffectiveLayout::Sidebar)
            });
            let full = Rect::new(0., 0., 300., 520.);
            assert_eq!(pane_body(&layout, full), full);
            layout.browser_theme = Some(theme);
            for height in 0..940 {
                let pane = Rect::new(200., 85., 513., height as f32);
                let body = pane_body(&layout, pane);
                let rim = match height {
                    0..=109 => 0.,
                    110 => 1.,
                    _ => FOCUS_RING_WIDTH,
                };
                assert_eq!(
                    (body.x, body.right(), body.bottom()),
                    (pane.x + rim, pane.right() - rim, pane.bottom() - rim)
                );
                assert!(body.h >= tabs::MIN_BODY.min(pane.h));
                assert_eq!(body.y - pane.y, if height >= 109 { 45. } else { 0. });
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn real_headers_follow_split_focus_and_leave_navigation_inside_the_pane(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::{Browser, SteppedClock, tab_selector};
        use yukon_state::settings::SettingsPatch;
        let _clock = SteppedClock::start();
        let browser = Browser::open_themed(cx);
        let left = browser.new_tab(cx, "https://left.example/");
        let right = browser.new_tab(cx, "https://right.example/");
        browser.split_tabs(
            cx,
            vec![left.clone(), right.clone()],
            Orientation::Horizontal,
        );
        browser.settle_split_motion(cx);
        for theme in ["lagoon", "carbon", "canoe"] {
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            browser.settle_split_motion(cx);
            for id in [&left, &right] {
                let title = browser.drawn(cx, tab_selector("split-title", id));
                let body = browser.drawn(cx, tab_selector("split-body", id));
                assert_eq!(title.size.height, px(tabs::HEADER));
                assert_eq!(body.top(), title.bottom());
                assert_eq!(body.left(), title.left() + px(FOCUS_RING_WIDTH));
                assert_eq!(body.right(), title.right() - px(FOCUS_RING_WIDTH));
                browser.click(cx, tab_selector("split-title", id));
                assert_eq!(browser.active(), *id);
            }
        }
        browser.click(cx, tab_selector("split-title-expand", &right));
        browser.settle_split_motion(cx);
        assert!(browser.state().split_of(right.as_str()).is_none());
        assert!(browser.state().tab(left.as_str()).is_some());
        assert!(browser.state().tab(right.as_str()).is_some());
    }
}
