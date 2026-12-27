use super::*;
use crate::primitives::tokens::{self, shadow};
use gpui::{ObjectFit, img};
use yukon_theme::layout::navigation::overview;

fn domain(row: &Row) -> String {
    if let RowKind::Tab {
        where_: Some(window),
        ..
    } = &row.kind
    {
        return format!("{} · {}", window, host_of(&row.url));
    }
    if row.url.is_empty() {
        "yukon://newtab".to_owned()
    } else {
        let host = host_of(&row.url);
        if host.is_empty() {
            display_url(&row.url)
        } else {
            host
        }
    }
}

fn home_preview(c: &Chrome, tab: &Tab, w: f32, h: f32) -> Div {
    let p = c.p;
    let scale = (w / 310.).min(h / 175.);
    let leading = p.browser_theme == BrowserTheme::Canoe;
    let carbon = p.browser_theme == BrowserTheme::Carbon;
    let ink = if p.browser_theme == BrowserTheme::Lagoon {
        hsla(yukon_theme::RgbaColor::WHITE)
    } else {
        p.text
    };
    let mark = if carbon {
        div()
            .text_size(px(25. * scale))
            .child(chrono::Local::now().format("%H:%M").to_string())
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(5. * scale))
            .text_size(px(20. * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .child(img(crate::ntp::yukon_logo()).size(px(23. * scale)))
            .child("Yukon")
    };
    let links = crate::ntp::overview_favorites(c, tab, 15. * scale);
    div()
        .absolute()
        .left_0()
        .top_0()
        .w(px(if leading { w * 0.7 } else { w }))
        .h(px(if leading { h * 0.7 } else { h }))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10. * scale))
        .text_color(ink)
        .child(mark.line_height(px(25. * scale)))
        .child(
            div()
                .flex()
                .items_center()
                .px(px(8. * scale))
                .gap(px(5. * scale))
                .w(px(w * 0.57))
                .h(px(20. * scale))
                .rounded(px(if p.dark { 4. } else { 10. } * scale))
                .bg(p.panel)
                .text_color(p.text_secondary)
                .text_size(px(8. * scale))
                .line_height(px(10. * scale))
                .child(icon(Icon::Search, 8. * scale, p.text_secondary))
                .child(div().truncate().child(t("Search or enter address"))),
        )
        .when(!links.is_empty(), |body| {
            body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10. * scale))
                    .children(links),
            )
        })
}

fn preview(
    c: &Chrome,
    m: Overview,
    row: &Row,
    tab: Option<&Tab>,
    active: bool,
    selected: bool,
) -> AnyElement {
    let p = c.p;
    let [w, h] = m.preview;
    let mut body = div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .rounded(px(m.corner))
        .bg(p.panel)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center();
    if let Some(tab) = tab
        && tab.shows_new_tab()
        && !c.shows_extension_new_tab_page(Some(tab))
        && !tab.profile_id.is_incognito()
    {
        body = body
            .child(crate::wallpaper::Poster {
                theme: p.browser_theme,
                dark: p.dark,
                radius: m.corner,
            })
            .child(home_preview(c, tab, w, h));
    } else if let Some(tab) = tab
        && let Some(picture) = c.host.tab_picture(&tab.id)
    {
        body = body.child(
            img(picture)
                .size_full()
                .rounded(px(m.corner))
                .object_fit(ObjectFit::Cover),
        );
    } else if let Some(tab) = tab
        && !tab.profile_id.is_incognito()
        && tab.page.has_page()
        && !tab.live.loading
        && (tab.url.starts_with("http://") || tab.url.starts_with("https://"))
        && let Some(image) = c.host.tab_preview(&tab.id, active)
    {
        body = body.child(
            img(image)
                .size_full()
                .rounded(px(m.corner))
                .object_fit(ObjectFit::Cover),
        );
    } else {
        body = body
            .flex_col()
            .gap(px(space::S))
            .child(results::row_icon(c, row))
            .when(!m.list, |body| {
                body.child(
                    div()
                        .max_w_full()
                        .px(px(space::L))
                        .truncate()
                        .text_size(px(type_size::body()))
                        .text_color(p.text_secondary)
                        .child(domain(row)),
                )
            });
    }
    let rim = if active { p.accent } else { p.text_secondary };
    let outer = div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .when(!m.list, |pane| {
            pane.rounded(px(m.corner))
                .shadow(tokens::shadows(&shadow::CONTACT, p.dark))
        })
        .child(body)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(m.corner))
                .border_1()
                .border_color(p.divider),
        );
    outer
        .when(!m.list && (active || selected), |card| {
            card.child(
                div()
                    .absolute()
                    .left(px(-tabs::SELECTED_OFFSET))
                    .top(px(-tabs::SELECTED_OFFSET))
                    .w(px(w + 2. * tabs::SELECTED_OFFSET))
                    .h(px(h + 2. * tabs::SELECTED_OFFSET))
                    .rounded(px(m.corner + tabs::SELECTED_OFFSET))
                    .border(px(tabs::SELECTED))
                    .border_color(rim),
            )
        })
        .into_any_element()
}

fn close_button(c: &Chrome, tab: &Tab, index: usize) -> IconButton {
    let control = crate::sidebar::tab_row::close_control(c, tab);
    let id = SharedString::from(format!("tabs-close:{index}"));
    let emit = c.emit.clone();
    let tab = tab.id.clone();
    IconButton::new(id.clone(), control.glyph, c.p)
        .selector(id)
        .square(tabs::LABEL, radius::toolbar())
        .glyph(12.)
        .color(c.p.text_secondary)
        .label(control.tooltip.clone())
        .tooltip(control.tooltip, c.p)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            emit.send(Msg::PressTabClose(tab.clone()), window, cx);
        })
}

pub(super) fn render(
    c: &Chrome,
    m: Overview,
    row: &Row,
    index: usize,
    selected: bool,
    keys: &HashMap<TabId, String>,
) -> AnyElement {
    let p = c.p;
    let key = c.window.id.as_str().to_owned();
    let msg = chosen_msg(row, &c.window.id);
    let emit = c.emit.clone();
    let tab = match &row.kind {
        RowKind::Tab { id, .. } => c.state.tab(id.as_str()).map(AsRef::as_ref),
        RowKind::Closed { .. } => None,
    };
    let active = tab.is_some_and(|tab| c.is_active(&tab.id));
    let muted = tab.is_some_and(|tab| yukon_state::mute::mute_state(c.state, tab).is_some());
    let audible =
        c.state.settings.show_tab_audio_icon && (muted || tab.is_some_and(|tab| tab.live.audible));
    let label = if row.title == "New Tab" || row.title.is_empty() {
        t("New Tab").to_owned()
    } else {
        row.title.clone()
    };
    let narrow = m.width < 650.;
    let id = SharedString::from(format!("search-row:{index}"));
    let body = TabControl::action(
        id,
        label.clone(),
        if m.list {
            tabs::LIST_ROW
        } else {
            m.preview[1] + tabs::TITLE_GAP + tabs::LABEL
        },
        if m.list { tabs::LIST_RADIUS } else { m.corner },
    )
    .debug_selector(move || format!("search-row:{index}"))
    .w(px(if m.list { m.width } else { m.preview[0] }))
    .flex_none()
    .when(!m.list, |tile| {
        tile.flex_col().items_start().gap(px(tabs::TITLE_GAP))
    })
    .when(m.list, |tile| {
        let fill = if active {
            Some(p.text.opacity(overview::active_row_fill(p.surface_dark)))
        } else {
            selected.then_some(p.tab_hover)
        };
        let tile = TabControl::content_inset(tile, space::XL, space::XL);
        TabControl::backing(tile, fill).gap(px(space::XL))
    })
    .when(!m.list || m.width >= 380., |tile| {
        tile.child(preview(c, m, row, tab, active, selected))
    })
    .child(
        div()
            .flex()
            .items_center()
            .when(m.list, |line| line.flex_1().min_w_0().gap(px(space::XL)))
            .when(!m.list, |line| {
                line.w_full()
                    .px(px(tabs::CELL_INSET))
                    .gap(px(overview::GRID_ICON_GAP))
                    .h(px(tabs::LABEL))
            })
            .child(
                if tab.is_some_and(|tab| {
                    tab.shows_new_tab() && !c.shows_extension_new_tab_page(Some(tab))
                }) {
                    img(crate::ntp::yukon_logo())
                        .size(px(17.))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                } else {
                    results::row_icon(c, row)
                },
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .text_size(px(if m.list {
                        tabs::LIST_LABEL
                    } else {
                        tabs::GRID_LABEL
                    }))
                    .child(label),
            )
            .when(m.list && !narrow, |line| {
                let controls = 4. * space::XL + 54. + tabs::LABEL + tabs::LIST_CLOSE_GAP
                    - tabs::LIST_CLOSE_INSET
                    + if audible { 13. + space::XL } else { 0. };
                line.child(
                    div()
                        .w(px((m.width - tabs::LIST_COLUMN - controls).max(60.)))
                        .truncate()
                        .text_size(px(tabs::DOMAIN))
                        .text_color(p.text_secondary)
                        .child(domain(row)),
                )
            })
            .when(audible, |line| {
                line.child(icon(
                    if muted {
                        Icon::SpeakerSlash
                    } else {
                        Icon::Speaker
                    },
                    13.,
                    p.text_secondary,
                ))
            })
            .when(m.list && m.width >= 420., |line| {
                line.child(div().flex_none().w(px(54.)).flex().justify_end().when_some(
                    tab.and_then(|tab| keys.get(&tab.id).cloned()),
                    |keycap, k| keycap.child(shortcut_hint(k, p)),
                ))
            })
            .when_some(tab, |line, tab| {
                line.child(
                    div()
                        .flex_none()
                        .when(m.list, |box_| {
                            box_.ml(px(tabs::LIST_CLOSE_GAP))
                                .mr(px(-tabs::LIST_CLOSE_INSET))
                        })
                        .child(close_button(c, tab, index)),
                )
            })
            .when(tab.is_none(), |line| {
                line.child(
                    div()
                        .size(px(tabs::LABEL))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(Icon::History, 14., p.text_secondary)),
                )
            }),
    );
    let pick = select(key.clone(), index);
    body.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_hover(pick)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            close(&key);
            emit.send(msg.clone(), window, cx);
            window.refresh();
        })
        .into_any_element()
}
