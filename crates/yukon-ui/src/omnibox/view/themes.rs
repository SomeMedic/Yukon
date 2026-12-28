use super::*;
use crate::omnibox::frame::SearchFrame;
use crate::primitives::controls::{KeyCap, PagePanel, PushButton};
use crate::primitives::tokens::{space, type_size};
use yukon_theme::BrowserTheme::{Canoe, Carbon, Lagoon};
use yukon_theme::RgbaColor;
use yukon_theme::layout::search::{self, SearchLayout};

pub(crate) fn enabled(c: &Chrome) -> bool {
    c.layout.browser_theme.is_some()
        && (c.private_home() || (!incognito(c) && !c.window.profile_id.is_incognito()))
}

pub(in crate::omnibox) fn home(panel: &CommandPanel) -> bool {
    panel.variant.hero() && !panel.list_shown()
}

pub(super) fn group(c: &Chrome, panel: &CommandPanel) -> Option<usize> {
    if c.p.browser_theme != Carbon {
        return None;
    }
    local_group(&panel.result.items)
}

fn local_group(items: &[Suggestion]) -> Option<usize> {
    let local = |item: &Suggestion| match item {
        Suggestion::Page {
            tab_id: None,
            bookmarked,
            visited,
            ..
        } => *bookmarked || *visited,
        _ => false,
    };
    let first = items
        .iter()
        .rposition(|item| !local(item))
        .map_or(1, |index| index + 1);
    if first < items.len() {
        return Some(first);
    }
    let boundary = items.iter().rposition(|item| {
        !matches!(
            item,
            Suggestion::Action { .. }
                | Suggestion::Extension { .. }
                | Suggestion::Page {
                    tab_id: Some(_),
                    ..
                }
        ) && !local(item)
    })? + 1;
    (boundary < items.len()).then_some(boundary)
}

pub(in crate::omnibox) fn geometry(c: &Chrome, panel: &CommandPanel) -> SearchFrame {
    if home(panel) {
        return SearchFrame {
            rect: crate::ntp::hero_geometry(c, c.layout.page(), false).bar,
            list: 0.,
            footer: false,
        };
    }
    SearchFrame::fit(
        c.p.browser_theme,
        c.layout.width,
        c.layout.height,
        panel.result.items.len(),
        group(c, panel).is_some_and(|index| index < search::VISIBLE_ROWS),
        panel.compact_at_start(&c.state.settings),
    )
}

pub(crate) fn style(c: &Chrome, home: bool) -> InputStyle {
    let p = c.p;
    let metrics = SearchLayout::of(p.browser_theme);
    if home && c.private_home() {
        let private = c.look.private_home_palette();
        return InputStyle {
            text: private.text,
            placeholder: if private.browser_theme == Lagoon {
                private.text
            } else {
                private.text_secondary
            },
            caret: private.accent,
            font_size: yukon_theme::layout::session_pages::HINT,
            weight: FontWeight::MEDIUM,
            ..InputStyle::palette(&private)
        };
    }
    let glass = home && p.browser_theme == Lagoon && p.glass;
    let ink = if glass {
        hsla(RgbaColor::WHITE)
    } else {
        p.text
    };
    InputStyle {
        text: ink,
        placeholder: if glass || (home && !c.look.high_contrast) {
            ink.opacity(search::placeholder_alpha(p.browser_theme, glass))
        } else {
            p.text_secondary
        },
        caret: if glass { ink } else { p.accent },
        font_size: if home {
            metrics.home_text
        } else {
            metrics.text
        },
        weight: FontWeight::MEDIUM,
        ..InputStyle::palette(p)
    }
}

pub(in crate::omnibox) fn radius(c: &Chrome, home: bool) -> f32 {
    let metrics = SearchLayout::of(c.p.browser_theme);
    if home && c.private_home() {
        yukon_theme::layout::session_pages::PrivateLayout::of(c.p.browser_theme).radius
    } else if home {
        metrics.home_radius
    } else {
        metrics.radius
    }
}

pub(super) fn shell(c: &Chrome, id: &'static str, home: bool) -> PagePanel {
    let p = c.p;
    let t = p.browser_theme;
    let radius = radius(c, home);
    let metrics = SearchLayout::of(t);
    let shade = hsla(RgbaColor::BLACK).opacity(metrics.shadow.opacity(p.dark));
    let shadows = vec![level_shadow(shade, &metrics.shadow)];
    if t == Lagoon && p.glass && !home {
        return p
            .passive_command_panel(id, radius)
            .shadow(shadows)
            .shadow_outside_only()
            .when(
                !c.look.high_contrast && p.browser_surface_fill.is_some(),
                |shell| {
                    shell.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(radius))
                            .bg(hsla(search::lagoon_glass_tint(p.dark))),
                    )
                },
            );
    }
    let base = div().id(id).relative().rounded(px(radius));
    let plate = if home && c.private_home() {
        let private = c.look.private_home_palette();
        let fill = if t == Lagoon && private.glass && !c.look.high_contrast {
            private
                .panel
                .opacity(search::private_glass_alpha(private.dark))
        } else {
            private.panel
        };
        let edge = if t == Canoe {
            private
                .text
                .opacity(yukon_theme::layout::CANOE_PAGE_EDGE_ALPHA)
        } else {
            private.divider
        };
        base.bg(fill).child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border_1()
                .border_color(edge),
        )
    } else if t == Lagoon && p.glass {
        let bar = crate::ntp::hero_geometry(c, c.layout.page(), false).bar;
        base.child(crate::window::browser_surface::water_glass(c, bar, radius))
    } else {
        let fill = match (t, home, p.dark) {
            _ if p.browser_surface_fill.is_none() => p.ntp_bar,
            (Canoe, true, false) => hsla(search::CANOE_FIELD),
            (Canoe, false, false) => hsla(search::CANOE_PANEL),
            (Carbon, true, _) if crate::look::glass_permitted() => {
                p.panel.opacity(search::CARBON_HOME_FILL_ALPHA)
            }
            _ => p.panel,
        };
        let (ink, thickness) = search::field_outline(t, home)
            .map(|(alpha, thickness)| (p.text.opacity(alpha), thickness))
            .unwrap_or((p.divider, HAIRLINE));
        base.bg(fill)
            .when(!home, |this| this.shadow(shadows))
            .when(home && t == Canoe, |this| {
                this.shadow(vec![crate::primitives::controls::shadow(
                    p.text.opacity(search::CANOE_HOME_SHADOW_ALPHA),
                    3.,
                    0.,
                )])
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
                    .border(px(thickness))
                    .border_color(ink),
            )
    };
    crate::content::web_slot::page_hole_shell(plate, radius)
}

pub(super) fn dim(c: &Chrome, content: AnyElement, shown: f32) -> AnyElement {
    let mut tint = search::scrim(c.p.browser_theme, c.p.dark);
    tint.a *= shown;
    div()
        .absolute()
        .inset_0()
        .bg(hsla(tint))
        .child(crate::content::web_slot::page_shade(tint.a))
        .child(content)
        .into_any_element()
}

fn submit(c: &Chrome, home: bool, can_go: bool) -> AnyElement {
    let side = if home && c.private_home() {
        38.
    } else if home {
        search::HERO_BUTTON
    } else {
        search::BUTTON
    };
    let fill = hsla(search::CANOE_ACTION);
    let emit = c.emit.clone();
    IconButton::new("command-go", Icon::ArrowRight, c.p)
        .selector("command-go")
        .square(side, side / 2.)
        .glyph(side / 2.)
        .color(hsla(RgbaColor::WHITE))
        .toggled(Some(fill))
        .fills(
            fill.opacity(search::CANOE_HOVER_ALPHA),
            fill.opacity(search::CANOE_PRESSED_ALPHA),
        )
        .tooltip("Go", c.p)
        .on_click(move |_, window, cx| {
            let msg = if can_go {
                Msg::Panel(PanelMsg::Go)
            } else {
                Msg::OpenCommandPanel {
                    new_tab: false,
                    text: None,
                }
            };
            emit.send(msg, window, cx)
        })
        .into_any_element()
}

fn mic(c: &Chrome, home: bool, ink: Hsla, resting: bool) -> AnyElement {
    let emit = c.emit.clone();
    let id = if home { "ntp-mic" } else { "command-mic" };
    IconButton::new(id, Icon::Mic, c.p)
        .selector(id)
        .size(icon_button::L)
        .glyph(if home && c.private_home() {
            17.
        } else if home {
            19.
        } else {
            16.
        })
        .color(ink)
        .tooltip("Dictate", c.p)
        .on_click(move |_, window, cx| {
            if resting {
                emit.send(
                    Msg::OpenCommandPanel {
                        new_tab: false,
                        text: None,
                    },
                    window,
                    cx,
                );
                emit.defer(Msg::Panel(PanelMsg::Dictate), window, cx);
            } else {
                emit.send(Msg::Panel(PanelMsg::Dictate), window, cx)
            }
        })
        .into_any_element()
}

fn search_actions(c: &Chrome) -> gpui::Stateful<gpui::Div> {
    let emit = c.emit.clone();
    PushButton::surface(
        "command-add",
        crate::i18n::t("Search options"),
        move |event, window, cx| {
            emit.send(
                Msg::Panel(PanelMsg::AddMenu(Some(event.position()))),
                window,
                cx,
            )
        },
    )
    .debug_selector(|| "command-add".into())
    .cursor_pointer()
    .flex()
    .items_center()
    .gap(px(DROPDOWN_RIGHT))
    .min_w_0()
}

fn shortcut(p: &crate::look::Palette, label: &'static str, high_contrast: bool) -> gpui::Div {
    let base = if p.dark {
        RgbaColor::WHITE
    } else {
        RgbaColor::BLACK
    };
    KeyCap::hint(label, p)
        .flex_none()
        .w_auto()
        .h(px(search::KEY_HEIGHT))
        .px(px(search::KEY_INSET))
        .rounded(px(search::KEY_RADIUS))
        .text_size(px(type_size::body()))
        .when(!high_contrast, |key| {
            key.bg(hsla(base).opacity(search::KEY_ALPHA))
        })
}

fn field(
    c: &Chrome,
    panel: Option<&CommandPanel>,
    input: AnyElement,
    home: bool,
    height: f32,
    footer: bool,
) -> gpui::Div {
    let private = home && c.private_home();
    let private_palette = private.then(|| c.look.private_home_palette());
    let p = private_palette.as_ref().unwrap_or(c.p);
    let t = p.browser_theme;
    let metrics = SearchLayout::of(t);
    let pad = if private {
        21.
    } else if home {
        metrics.home_inset
    } else {
        search::FIELD_PAD
    };
    let right = if private {
        if t == Canoe { 9. } else { 17. }
    } else if home && t == Canoe {
        search::LIST_INSET
    } else {
        pad
    };
    let ink = style(c, home).placeholder;
    let glyph = if private {
        18.
    } else if home && t == Lagoon {
        21.
    } else if home && t == Carbon {
        19.
    } else {
        20.
    };
    let scope = panel.and_then(|panel| panel.scope.as_ref());
    let key = |label| shortcut(p, label, c.look.high_contrast).into_any_element();
    let end = match (t, home) {
        (Canoe, _) => submit(c, home, panel.is_some_and(CommandPanel::go_enabled)),
        (Lagoon, true) => mic(c, home, ink, panel.is_none()),
        (Carbon, true) if cfg!(target_os = "macos") => key("⌘ L"),
        (Carbon, true) => key("Ctrl L"),
        _ => key("esc"),
    };
    div()
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .pl(px(pad))
        .pr(px(right))
        .gap(px(if private {
            14.
        } else if home && t == Lagoon {
            space::XL
        } else {
            search::ICON_GAP
        }))
        .child(
            div()
                .debug_selector(|| "command-leading-icon".into())
                .flex_none()
                .size(px(glyph))
                .child(if panel.is_some() && (t != Lagoon || !footer) {
                    search_actions(c)
                        .child(icon(Icon::Search, glyph, ink))
                        .into_any_element()
                } else {
                    icon(Icon::Search, glyph, ink).into_any_element()
                }),
        )
        .when_some(scope, |this, scope| this.child(scope_chip(c, scope, home)))
        .child(
            div()
                .debug_selector(|| "command-field".into())
                .flex_1()
                .min_w_0()
                .child(input),
        )
        .child(end)
}

pub(super) fn resting(c: &Chrome, bar: Rect) -> AnyElement {
    let paint = style(c, true);
    let label = crate::omnibox::placeholder(None, c.private_home());
    let input = PushButton::surface(
        "ntp-focus",
        label.clone(),
        c.emit.click(Msg::OpenCommandPanel {
            new_tab: false,
            text: None,
        }),
    )
    .cursor_text()
    .flex()
    .items_center()
    .h(px(bar.h))
    .text_color(paint.placeholder)
    .text_size(px(paint.font_size))
    .font_weight(paint.weight)
    .child(div().min_w_0().truncate().child(SharedString::from(label)))
    .into_any_element();
    shell(c, "ntp-bar", true)
        .debug_selector(|| "ntp-bar".into())
        .absolute()
        .left(px(bar.x))
        .top(px(bar.y))
        .w(px(bar.w))
        .child(crate::onboarding::tour::probe(
            c.window.id.clone(),
            crate::onboarding::tour::Anchor::CommandBar,
        ))
        .child(field(c, None, input, true, bar.h, false))
        .into_any_element()
}

fn footer(c: &Chrome, panel: &CommandPanel) -> gpui::Div {
    let p = c.p;
    let carbon = p.browser_theme == Carbon;
    let mut row = div()
        .flex()
        .items_center()
        .flex_none()
        .h(px(search::FOOTER_HEIGHT))
        .border_t(px(HAIRLINE))
        .border_color(p.divider)
        .px(px(search::FIELD_PAD))
        .gap(px(DROPDOWN_RIGHT))
        .text_size(px(if carbon {
            type_size::small()
        } else {
            type_size::body()
        }))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary);
    if carbon {
        row = row
            .child("↑↓")
            .child(crate::i18n::t("Select"))
            .child(div().flex_1())
            .child(
                PushButton::surface("command-go", "Go", c.emit.click(Msg::Panel(PanelMsg::Go)))
                    .debug_selector(|| "command-go".into())
                    .flex()
                    .items_center()
                    .gap(px(DROPDOWN_RIGHT))
                    .cursor_pointer()
                    .child(crate::i18n::t("Go"))
                    .child(shortcut(p, "↵", c.look.high_contrast)),
            );
    } else {
        let engine = c.state.default_search_engine();
        let icon_data = favicon_of(&engine.url, None, None, &engine.name);
        row = row
            .child(
                search_actions(c)
                    .child(render_favicon(&icon_data, ROW_ICON_BOX, p))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(engine.name)),
                    )
                    .child(icon(Icon::ChevronDown, ROW_GAP, p.text_secondary)),
            )
            .child(div().flex_1())
            .child(mic(c, false, p.text_secondary, false));
    }
    row.when(
        panel.variant == Variant::Dropdown && c.active.is_some_and(|t| !t.url.is_empty()),
        |this| this.child(site_controls_button(c)),
    )
}

pub(super) fn content(c: &Chrome, panel: &CommandPanel, input: AnyElement) -> gpui::Div {
    let frame = geometry(c, panel);
    let home = home(panel);
    let bottom = c.p.browser_theme == Canoe;
    let field = field(
        c,
        Some(panel),
        input,
        home,
        if home {
            frame.rect.h
        } else {
            search::FIELD_HEIGHT.min(frame.rect.h)
        },
        frame.footer,
    );
    if home {
        return field;
    }
    let emit = c.emit.clone();
    let results = div()
        .id("command-rows")
        .flex_none()
        .flex()
        .flex_col()
        .when(super::super::motion::live(), |this| {
            this.on_hover(move |over, window, cx| {
                emit.send(Msg::Panel(PanelMsg::RowsHovered(*over)), window, cx)
            })
        })
        .children(suggestion_list(c, panel, panel.variant));
    div()
        .flex()
        .flex_col()
        .when(bottom, |this| this.flex_col_reverse())
        .child(
            field
                .when(bottom && frame.list > 0., |this| {
                    this.border_t(px(HAIRLINE)).border_color(c.p.divider)
                })
                .when(!bottom && frame.list > 0., |this| {
                    this.border_b(px(HAIRLINE)).border_color(c.p.divider)
                }),
        )
        .child(results)
        .when(frame.footer, |this| this.child(footer(c, panel)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carbon_groups_saved_pages_after_the_primary_result_and_search() {
        let bookmark = || Suggestion::Page {
            url: "https://example.com/lake".into(),
            title: "Atlas".into(),
            favicon: None,
            tab_id: None,
            bookmarked: true,
            visited: false,
        };
        let web = || Suggestion::Search {
            query: "lake".into(),
            url: String::new(),
            engine: "Search".into(),
            suggested: false,
            bang: false,
        };
        assert_eq!(
            local_group(&[bookmark(), web(), bookmark(), bookmark()]),
            Some(2)
        );
        assert_eq!(local_group(&[web(), bookmark()]), Some(1));
        let command = || Suggestion::Action {
            id: "downloads".into(),
            title: "Downloads".into(),
            hint: None,
            icon: None,
        };
        assert_eq!(
            local_group(&[bookmark(), web(), command(), command()]),
            Some(2)
        );
        assert_eq!(local_group(&[web(), command(), bookmark()]), Some(2));
        assert_eq!(local_group(&[command(), command()]), None);
        assert_eq!(local_group(&[bookmark(), web()]), None);
        assert_eq!(local_group(&[bookmark()]), None);
        assert_eq!(local_group(&[]), None);
    }
}
