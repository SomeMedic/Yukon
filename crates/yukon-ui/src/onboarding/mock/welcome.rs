use super::*;
use crate::ntp;
use yukon_theme::BrowserTheme;

pub(super) fn page(k: Kit, theme: BrowserTheme) -> AnyElement {
    let s = k.g.s;
    let dark = k.look.dark;
    let colors = theme.colors(dark);
    let canoe = theme == BrowserTheme::Canoe;
    let title = k
        .label(
            42.,
            if dark || theme == BrowserTheme::Lagoon {
                RgbaColor::WHITE
            } else {
                colors.text
            },
            FontWeight::BOLD,
            "Yukon",
        )
        .when(canoe, |el| el.font_family("Georgia"));
    let brand = div()
        .flex()
        .items_center()
        .gap(px(10. * s))
        .child(gpui::img(ntp::yukon_logo()).size(px(48. * s)))
        .child(title);
    let bar = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(10. * s))
        .px(px(16. * s))
        .h(px(46. * s))
        .rounded(px(if theme == BrowserTheme::Carbon {
            12. * s
        } else {
            23. * s
        }))
        .bg(c(colors.panel))
        .border(px(FRAME_BORDER))
        .border_color(c(colors.divider))
        .child(k.glyph(
            "magnifyingglass",
            16.,
            colors.secondary,
            SymbolWeight::Regular,
            20.,
        ))
        .child(k.label(
            15.,
            colors.secondary,
            FontWeight::MEDIUM,
            "Search or enter address",
        ));
    k.page_fill(TOOLBAR_H, colors.surface)
        .overflow_hidden()
        .child(
            gpui::img(ntp::wallpaper(theme, dark))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(gpui::ObjectFit::Cover),
        )
        .child(
            fill()
                .flex()
                .flex_col()
                .p(px(48. * s))
                .when(!canoe, |el| el.justify_center())
                .when(theme == BrowserTheme::Lagoon, |el| el.items_center())
                .child(
                    div()
                        .w_full()
                        .max_w(px(408. * s))
                        .flex()
                        .flex_col()
                        .gap(px(18. * s))
                        .when(theme == BrowserTheme::Lagoon, |el| el.items_center())
                        .child(brand)
                        .child(bar),
                ),
        )
        .into_any_element()
}
