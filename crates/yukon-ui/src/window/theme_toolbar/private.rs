use super::{
    AnyElement, Chrome, Command, Icon, Rect, app_menu, at, button, div, hsla, ink, point, px,
    radius, space, t, window_menu,
};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::symbol_icon;
use gpui::{FontWeight, prelude::*};
use yukon_theme::BrowserTheme;
use yukon_theme::layout::navigation::toolbar as metrics;
use yukon_theme::layout::session_pages::{LINK, PRIVATE_HEADER, PrivateLayout, private_accent};
use yukon_theme::tokens::opacity;

pub(crate) fn private_header(c: &Chrome) -> AnyElement {
    let p = c.p;
    let theme = p.browser_theme;
    let glass = theme == BrowserTheme::Lagoon;
    let wide = c.layout.width >= 460.;
    let mut colors = ink(c, false);
    if glass {
        colors.icon = hsla(yukon_theme::RgbaColor::WHITE);
        colors.hover = colors.icon.opacity(opacity::CONTAINER_TINT_ALPHA);
        colors.pressed = colors.icon.opacity(opacity::TINT_BLEND);
    }
    let accent = if c.look.high_contrast {
        colors.icon
    } else {
        hsla(private_accent(theme, p.dark))
    };
    let shade = if glass {
        colors.icon.opacity(metrics::PRIVATE_BADGE_FILL)
    } else {
        p.row_selected
    };
    let label = t("Private browsing");
    let badge = div()
        .id("private-badge")
        .debug_selector(|| "private-badge".into())
        .a11y(Role::Group, label)
        .flex()
        .items_center()
        .text_color(accent)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(LINK))
        .gap(px(metrics::PRIVATE_GAP))
        .h(px(35.))
        .px(px(if wide { 15. } else { 8. }))
        .rounded(px(PrivateLayout::of(theme).badge))
        .bg(shade)
        .child(div().w(px(28.)).flex().justify_center().child(symbol_icon(
            "theatermasks.fill",
            Icon::Incognito,
            16.,
            accent,
        )))
        .when(wide, |d| d.child(label));
    let width = c.layout.width;
    let side = space::HUGE;
    let lead = if c.layout.lights.is_some() { 97. } else { 18. };
    let menu = app_menu::button(
        c.emit,
        p,
        Icon::Ellipsis,
        side,
        radius::toolbar(),
        17.,
        move || point(px(width - 33.), px(PRIVATE_HEADER - 8.)),
    )
    .color(colors.icon)
    .fills(colors.hover, colors.pressed);
    let tabs = button(
        c,
        colors,
        "toolbar-tabs",
        Command::SearchTabs,
        if glass { Icon::SidebarLeft } else { Icon::Tabs },
        17.,
    );
    at(Rect::new(0., 0., width, PRIVATE_HEADER))
        .when(!glass, |bar| bar.bg(hsla(theme.colors(p.dark).chrome)))
        .child(
            window_menu::toolbar(true, None)
                .absolute()
                .left(px(lead))
                .right_0()
                .top_0()
                .bottom_0(),
        )
        .child(at(Rect::new(lead, (PRIVATE_HEADER - side) / 2., side, side)).child(tabs))
        .child(
            div()
                .absolute()
                .right(px(18.))
                .top_0()
                .h_full()
                .flex()
                .items_center()
                .gap(px(if wide {
                    metrics::PRIVATE_GAP
                } else {
                    metrics::PRIVATE_COMPACT_GAP
                }))
                .child(badge.when(wide, |d| d.mr(px(space::XS))))
                .child(button(
                    c,
                    colors,
                    "toolbar-new-tab",
                    Command::NewTab,
                    Icon::Plus,
                    18.,
                ))
                .child(menu),
        )
        .into_any_element()
}
