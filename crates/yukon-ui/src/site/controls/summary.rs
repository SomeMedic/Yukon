use super::{
    Chrome, MenuTarget, Msg, SecurityLevel, SiteAnswer, SiteMsg, SitePanel, Tab, answer,
    connection_copy, connection_look, menu_click, model, permission_value_title, render_favicon,
    site_sound,
};
use crate::i18n::t;
use crate::icon_picker::symbols::SymbolWeight;
use crate::primitives::controls::{PushButton, Toggle, ToggleLook};
use crate::primitives::sheets::access::{self, DETAIL, LABEL};
use crate::primitives::tokens::space;
use crate::scale::px;
use crate::site::menus::SiteMenu;
use crate::site::parts::{sym, sym_weight};
use crate::window::layout::Rect;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*,
};
use yukon_theme::BrowserTheme;

pub(super) const WIDTH: f32 = 385.;
const INSET: f32 = 23.;
const BADGE: f32 = 40.;
const ROW: f32 = 47.;
const DOMAIN: f32 = 18.;
const VALUE: f32 = 14.;
const HEIGHT: f32 = 336.;
const KINDS: [&str; 4] = ["sound", "camera", "microphone", "notifications"];

pub(crate) fn seat(
    theme: BrowserTheme,
    width: f32,
    height: f32,
    pane: Rect,
    plate: Option<Rect>,
    expanded: bool,
) -> Rect {
    let pane = if pane.w < WIDTH + 16. {
        Rect::new(0., pane.y, width, pane.h)
    } else {
        pane
    };
    let w = WIDTH.min((pane.w - 16.).max(0.));
    let offset = match theme {
        BrowserTheme::Lagoon => 63.,
        BrowserTheme::Carbon => 0.,
        BrowserTheme::Canoe => -115.,
    };
    let desired_x = if theme.narrow(width) {
        pane.x + (pane.w - w) * 0.5
    } else {
        (width - w) * 0.5 + offset
    };
    let x = desired_x.clamp(pane.x + 8., (pane.right() - 8. - w).max(pane.x + 8.));
    let bottom = (height - 8.).min(pane.bottom() - 8.);
    let edge = crate::window::caption_buttons::top_below_corner_plate(plate, x, w, pane.y);
    let top = (edge + space::M).min(bottom);
    let y = if expanded {
        top
    } else if theme == BrowserTheme::Canoe {
        (bottom - HEIGHT - 31.).max(top)
    } else {
        (113_f32).clamp(top, (bottom - HEIGHT).max(top))
    };
    Rect::new(x, y, w, (bottom - y).max(0.))
}

fn header(c: &Chrome, tab: &Tab, data: &SitePanel) -> AnyElement {
    let p = c.p;
    let level = data
        .security
        .as_ref()
        .map_or(SecurityLevel::None, |security| security.level);
    let look = connection_look(level, p.destructive);
    let ink = look.color.unwrap_or(if level == SecurityLevel::Secure {
        p.success
    } else {
        p.text_secondary
    });
    let label = t(connection_copy(data.security.as_ref()).0);
    let host = model::security_display_origin(&tab.url);
    let open = menu_click(c, MenuTarget::Site(SiteMenu::Connection(tab.id.clone())));
    div()
        .flex()
        .items_center()
        .gap(px(space::L + space::XXS))
        .pb(px(space::XXL))
        .child(
            div()
                .flex_none()
                .size(px(BADGE))
                .rounded(px(BADGE * 0.22))
                .overflow_hidden()
                .child(render_favicon(&c.favicon(tab), BADGE, p)),
        )
        .child(
            PushButton::surface(
                "site-connection",
                format!("{host}, {label}"),
                move |event, window, cx| open(event, window, cx),
            )
            .debug_selector(|| "site-connection".into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .cursor_pointer()
            .child(
                div()
                    .text_size(px(DOMAIN))
                    .line_height(px(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal()
                    .child(host),
            )
            .child(
                div()
                    .flex()
                    .gap(px(space::S))
                    .items_center()
                    .child(sym(c, look.icon, 11., 13., ink))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(DETAIL))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .whitespace_normal()
                            .child(label),
                    ),
            )
            .map(|button| PushButton::row_feedback(button, p)),
        )
        .child(div().mr(px(-space::ML / 2.)).child(
            access::close("site-summary-close", c, c.emit.click(Msg::CloseOverlays)).glyph(13.),
        ))
        .into_any_element()
}

fn permission(
    c: &Chrome,
    tab: &Tab,
    data: &SitePanel,
    permission: &'static model::SitePermission,
) -> AnyElement {
    let p = c.p;
    let kind = permission.kind;
    let sound = site_sound(c, tab, data);
    let everywhere = c.state.settings.block_autoplay_everywhere;
    let value = model::permission_value(kind, data.settings.as_ref(), sound, everywhere);
    let name = t(permission.title);
    let title = t(permission_value_title(kind, data, sound, everywhere));
    let selected = match value {
        Some(model::SettingValue::Allow) => t("Allow"),
        Some(model::SettingValue::Block) => t("Deny"),
        _ => title,
    };
    let label = div()
        .flex()
        .items_center()
        .gap(px(space::L))
        .flex_1()
        .min_w_0()
        .child(sym_weight(
            c,
            permission.icon,
            16.,
            21.,
            SymbolWeight::Medium,
            p.text,
        ))
        .child(div().truncate().text_size(px(LABEL)).child(name));
    let id = SharedString::from(format!("site-permission:{kind}"));
    let selector = id.clone();
    if kind == "sound" {
        let tab = tab.id.clone();
        let emit = c.emit.clone();
        let on = value == Some(model::SettingValue::Allow);
        return div()
            .h(px(ROW))
            .debug_selector(move || selector.to_string())
            .flex()
            .items_center()
            .child(label)
            .child(
                Toggle::new(id, on, p)
                    .look(ToggleLook::Appearance)
                    .label(name)
                    .on_toggle(move |on, window, cx| {
                        emit.send(
                            answer(
                                &tab,
                                SiteAnswer::SetPermission {
                                    kind: kind.to_owned(),
                                    value: if on {
                                        model::SettingValue::Allow
                                    } else {
                                        model::SettingValue::Block
                                    },
                                },
                            ),
                            window,
                            cx,
                        );
                    }),
            )
            .into_any_element();
    }
    let menu = menu_click(
        c,
        MenuTarget::Site(SiteMenu::Permission {
            tab: tab.id.clone(),
            kind,
        }),
    );
    let ink = if value == Some(model::SettingValue::Block) {
        p.text_secondary
    } else {
        p.accent
    };
    PushButton::surface(id, format!("{name}, {title}"), move |event, window, cx| {
        menu(event, window, cx)
    })
    .debug_selector(move || selector.to_string())
    .h(px(ROW))
    .flex()
    .cursor_pointer()
    .items_center()
    .gap(px(space::L))
    .child(label)
    .child(
        div()
            .text_size(px(VALUE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .child(selected),
    )
    .child(sym_weight(
        c,
        "chevron.up.chevron.down",
        12.,
        14.,
        SymbolWeight::Medium,
        p.text_secondary,
    ))
    .map(|button| PushButton::row_feedback(button, p))
}

pub(super) fn details_link(c: &Chrome, expand: bool) -> AnyElement {
    let p = c.p;
    let id = if expand {
        "site-details"
    } else {
        "site-summary-back"
    };
    let label = if expand {
        t("All site settings")
    } else {
        t("Back")
    };
    let glyph = if expand {
        "arrow.up.right"
    } else {
        "chevron.left"
    };
    PushButton::surface(
        id,
        label,
        c.emit.click(Msg::Site(SiteMsg::ShowSiteDetails(expand))),
    )
    .debug_selector(move || id.into())
    .flex()
    .items_center()
    .justify_between()
    .min_h(px(18.))
    .line_height(px(18.))
    .cursor_pointer()
    .text_size(px(LABEL))
    .font_weight(FontWeight::MEDIUM)
    .text_color(p.accent)
    .child(label)
    .child(sym_weight(
        c,
        glyph,
        14.,
        16.,
        SymbolWeight::Medium,
        p.accent,
    ))
    .map(|button| PushButton::label_feedback(button, p.accent, p.form_accent_pressed))
}

pub(super) fn content(c: &Chrome, tab: &Tab, data: &SitePanel) -> AnyElement {
    let divider = || access::divider(c.p);
    div()
        .flex()
        .flex_col()
        .p(px(INSET - crate::primitives::controls::POPOVER_BORDER))
        .child(header(c, tab, data))
        .child(divider())
        .children(
            KINDS
                .into_iter()
                .filter_map(|kind| model::SITE_PERMISSIONS.iter().find(|p| p.kind == kind))
                .map(|item| permission(c, tab, data, item)),
        )
        .child(divider())
        .child(div().pt(px(INSET - space::XS)).child(details_link(c, true)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui::test]
    fn themed_site_summary_opens_details_and_keeps_the_permission_choices(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::{Browser, send_and_park};
        use yukon_state::settings::SettingsPatch;
        use yukon_state::windows::Popover;
        for theme in ["lagoon", "carbon", "canoe"] {
            let browser = Browser::open_themed(cx);
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            cx.simulate_window_resize(
                browser.handle.into(),
                gpui::size(gpui::px(1360.), gpui::px(852.)),
            );
            let tab = browser.new_tab(cx, "https://example.org/");
            browser.host.set_site_panel(
                tab,
                SitePanel {
                    settings: Some(model::SiteSettings::from_json(&serde_json::json!({
                        "camera":{"value":"ask","isDefault":true},
                        "microphone":{"value":"ask","isDefault":true},
                        "notifications":{"value":"block","isDefault":false},
                    }))),
                    ..Default::default()
                },
            );
            send_and_park(&browser, cx, Msg::TogglePopover(Popover::SiteControls));
            let bounds = browser.drawn(cx, "site-controls");
            assert_eq!(bounds.size.width, px(WIDTH));
            for selector in [
                "site-permission:sound",
                "site-permission:camera",
                "site-permission:microphone",
                "site-permission:notifications",
            ] {
                let row = browser.drawn(cx, selector);
                assert!(
                    row.top() >= bounds.top() && row.bottom() <= bounds.bottom(),
                    "{theme} {selector}"
                );
            }
            browser.click(cx, "site-details");
            assert!(
                browser.bounds(cx, "site-customize-address-bar").is_some(),
                "{theme}"
            );
            browser.click(cx, "site-summary-back");
            browser.click(cx, "site-summary-close");
            assert_eq!(crate::tests::support::popover(&browser), None);
        }
    }

    #[test]
    fn expanded_summary_moves_below_the_corner_only_if_the_window_buttons_overlap() {
        let pane = Rect::new(0., 0., 440., 700.);
        let plate = Rect::new(0., 0., 84., 30.);
        let shown = |plate| seat(BrowserTheme::Carbon, pane.w, pane.h, pane, plate, true);
        assert_eq!(shown(None).y, space::M);
        assert_eq!(shown(Some(plate)).y, plate.bottom() + space::M);
        assert_eq!(shown(Some(Rect::new(0., 0., 10., 30.))).y, space::M);
    }

    #[test]
    fn summary_centers_match_the_design_window() {
        for (theme, x, y) in [
            (BrowserTheme::Lagoon, 743., 281.),
            (BrowserTheme::Carbon, 680., 281.),
            (BrowserTheme::Canoe, 565., 566.),
        ] {
            let [left, top, right, bottom] = theme.insets(1360.);
            let pane = Rect::new(left, top, 1360. - left - right, 852. - top - bottom);
            let rect = seat(theme, 1360., 852., pane, None, false);
            assert_eq!(rect.x + rect.w * 0.5, x);
            assert_eq!(rect.y + HEIGHT * 0.5, y);
        }
    }

    #[test]
    fn site_details_are_within_the_current_page_and_above_canoe() {
        for theme in BrowserTheme::ALL {
            for width in [320., 640., 724., 900., 1360.] {
                let [left, top, right, bottom] = theme.insets(width);
                let pane = Rect::new(left, top, width - left - right, 852. - top - bottom);
                for expanded in [false, true] {
                    let rect = seat(theme, width, 852., pane, None, expanded);
                    assert!(
                        rect.x >= 0.
                            && rect.right() <= width
                            && rect.bottom() <= 852. - bottom
                            && rect.h >= HEIGHT
                    );
                    assert_eq!(rect.w, WIDTH.min(width - 16.));
                }
            }
        }
    }
}
