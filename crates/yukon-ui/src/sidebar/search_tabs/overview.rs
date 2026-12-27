use super::*;
use crate::i18n::t;
use crate::icon_picker::symbols::SymbolWeight;
use crate::keybindings::hint;
use crate::look::Palette;
use crate::primitives::controls::{IconButton, TabControl};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{self, radius, shadow, type_size};
use crate::primitives::tracked_text::tracked_text;
use gpui::{Div, FontWeight, ObjectFit, img};
use yukon_theme::BrowserTheme;
use yukon_theme::layout::tabs::{self, Overview};

pub(super) fn order(state: &BrowserState, window: &str, rows: &mut [Row]) {
    let positions: HashMap<_, _> = state
        .view_tabs(window, None)
        .into_iter()
        .enumerate()
        .map(|(i, tab)| (&tab.id, i))
        .collect();
    rows.sort_by_key(|r| match &r.kind {
        RowKind::Tab { id, .. } => positions.get(id).copied().unwrap_or(usize::MAX),
        _ => usize::MAX,
    });
}

pub(super) fn initial_index(sections: &[(&'static str, Vec<Row>)]) -> usize {
    match sections {
        [("Open Tabs" | "All Tabs", rows), ..] => rows
            .iter()
            .position(|row| {
                matches!(
                    row.kind,
                    RowKind::Tab {
                        current: true,
                        where_: None,
                        ..
                    }
                )
            })
            .unwrap_or(0),
        _ => first_selected_in(sections),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Section(&'static str),
    Results {
        section: usize,
        first: usize,
        offset: usize,
        count: usize,
        add: bool,
    },
    Add,
}

impl Line {
    fn height(self, m: Overview) -> f32 {
        match self {
            Self::Section(_) => tabs::SECTION,
            Self::Results { .. } => m.row_height(),
            Self::Add if m.list => tabs::ADD,
            Self::Add => m.row_height(),
        }
    }
    fn selected(self, index: usize) -> bool {
        matches!(self, Self::Results { first, count, .. } if (first..first + count).contains(&index))
    }
}

fn lines(sections: &[(&'static str, Vec<Row>)], columns: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut index = 0;
    let mut added = false;
    for (section, (title, rows)) in sections.iter().enumerate() {
        if !added && *title == "Recently Closed" {
            lines.push(Line::Add);
            added = true;
        }
        if rows.is_empty() {
            continue;
        }
        if !matches!(*title, "Open Tabs" | "All Tabs") || section > 0 {
            lines.push(Line::Section(title));
        }
        let last_open = sections[section + 1..]
            .iter()
            .all(|(label, rows)| *label == "Recently Closed" || rows.is_empty());
        for offset in (0..rows.len()).step_by(columns) {
            let count = (rows.len() - offset).min(columns);
            let add = !added && last_open && count < columns;
            lines.push(Line::Results {
                section,
                first: index,
                offset,
                count,
                add,
            });
            index += count;
            added |= add;
        }
    }
    if !added {
        lines.push(Line::Add)
    }
    lines
}

fn switch_view(c: &Chrome, list: bool, selected: bool) -> IconButton {
    let key = c.window.id.as_str().to_owned();
    let (id, glyph, title) = if list {
        ("tabs-list", Icon::ListBullet, "List")
    } else {
        ("tabs-grid", Icon::Grid, "Grid")
    };
    let button = IconButton::new(id, glyph, c.p);
    let button = if !list && selected {
        button.symbol_name("square.grid.2x2.fill")
    } else {
        button
    };
    button
        .selector(id)
        .square(space::HUGE, radius::toolbar())
        .glyph(if list || selected { 15. } else { 16. })
        .weight(if list && selected {
            SymbolWeight::Semibold
        } else {
            SymbolWeight::Medium
        })
        .color(if selected {
            c.p.text
        } else {
            c.p.text_secondary
        })
        .toggled((selected && c.p.browser_theme == BrowserTheme::Carbon).then_some(c.p.divider))
        .label(t(title))
        .tooltip(t(title), c.p)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            OPEN.with(|s| {
                if let Some(search) = s.borrow_mut().get_mut(&key) {
                    search.list = Some(list);
                    search.needs_scroll = true;
                }
            });
            window.refresh();
        })
}

fn open_new(c: &Chrome) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let emit = c.emit.clone();
    let key = c.window.id.as_str().to_owned();
    move |_, window, cx| {
        cx.stop_propagation();
        close(&key);
        emit.send(Msg::command("newTab"), window, cx);
        window.refresh();
    }
}

fn shortcut_label(chord: String) -> String {
    let key = chord.trim_start_matches(['⌃', '⌥', '⇧', '⌘', '🌐']);
    if key.is_empty() || key.len() == chord.len() || key.starts_with(' ') {
        chord
    } else {
        format!("{} {key}", &chord[..chord.len() - key.len()])
    }
}

fn shortcut_hint(chord: String, p: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(tabs::SHORTCUT_HEIGHT))
        .px(px(tabs::SHORTCUT_PADDING))
        .rounded(px(tabs::SHORTCUT_RADIUS))
        .bg(p.text.opacity(0.065))
        .text_size(px(tabs::SHORTCUT_LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary)
        .child(shortcut_label(chord))
}

fn add_tile(c: &Chrome, m: Overview) -> AnyElement {
    let p = c.p;
    let title = t(if m.list { "New Tab" } else { "Open Tab" });
    let [width, height] = m.preview;
    let tile = TabControl::action(
        "tabs-add",
        title,
        if m.list { tabs::ADD } else { height },
        m.corner,
    )
    .debug_selector(|| "tabs-add".into())
    .w(px(if m.list { m.width } else { width }))
    .flex_none()
    .text_color(p.text_secondary)
    .font_weight(FontWeight::MEDIUM)
    .gap(px(if m.list { space::L } else { 11. }))
    .when(!m.list, |tile| {
        tile.flex_col()
            .justify_center()
            .border(px(tabs::GRID_DASH))
            .border_dashed()
            .border_color(p.divider)
    })
    .when(m.list, |tile| tile.px(px(space::XL)))
    .child(icon(
        Icon::Plus,
        if m.list { 14. } else { 25. },
        p.text_secondary,
    ))
    .child(
        div()
            .text_size(px(if m.list {
                tabs::SEARCH_LABEL
            } else {
                tabs::DOMAIN
            }))
            .child(title),
    )
    .when(m.list, |tile| {
        tile.child(div().flex_1())
            .when_some(hint(c.state, "newTab"), |tile, k| {
                tile.child(shortcut_hint(k, p))
            })
    });
    TabControl::interactive(tile, p)
        .on_click(open_new(c))
        .into_any_element()
}

fn header(c: &Chrome, m: Overview, count: usize, input: Entity<TextInput>) -> Div {
    let p = c.p;
    let carbon = p.browser_theme == BrowserTheme::Carbon;
    let gap = if m.list { 24. } else { 18. };
    let height = m.heading_height;
    let heading = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(if m.list { space::XL } else { space::M }))
        .w_full()
        .h(px(height))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .when(p.browser_theme == BrowserTheme::Canoe, |h| {
                    h.font_family("Georgia")
                })
                .child(
                    tracked_text(
                        t("Tabs"),
                        m.heading,
                        height,
                        yukon_theme::layout::appearance::tracking(p.browser_theme, m.heading),
                    )
                    .weight(if carbon {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::BOLD
                    })
                    .color(p.text),
                ),
        )
        .when(m.list, |h| {
            h.child(
                div()
                    .font_family(crate::look::mono_font())
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(type_size::small()))
                    .text_color(p.text_secondary)
                    .child(format!("{count:02}")),
            )
        })
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::S))
                .when(!carbon, |box_| {
                    box_.px(px(5.))
                        .h(px(34.))
                        .rounded(px(tabs::LIST_RADIUS))
                        .bg(p.divider.opacity(0.52))
                })
                .child(switch_view(c, false, !m.list))
                .child(switch_view(c, true, m.list)),
        )
        .when(!m.list, |h| {
            h.child(
                div().mr(px(-space::M)).child(
                    IconButton::new("tabs-new", Icon::Plus, p)
                        .selector("tabs-new")
                        .square(space::HUGE, radius::toolbar())
                        .glyph(17.)
                        .color(p.accent)
                        .label(t("New Tab"))
                        .tooltip(t("New Tab"), p)
                        .on_click(open_new(c)),
                ),
            )
        });
    let field = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(if m.list { space::L } else { 9. }))
        .w_full()
        .h(px(m.search))
        .mt(px(gap))
        .px(px(if m.list { space::XL } else { 14. }))
        .rounded(px(m.search_corner))
        .bg(p.panel)
        .border_1()
        .border_color(p.divider)
        .child(
            icon(
                Icon::Search,
                if m.list { 16. } else { tabs::SEARCH_LABEL },
                p.text_secondary,
            )
            .weight(SymbolWeight::Medium),
        )
        .child(div().flex_1().min_w_0().child(input))
        .when_some(hint(c.state, "findInPage"), |field, k| {
            field.child(shortcut_hint(k, p))
        });
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .child(heading)
        .child(field)
        .pb(px(if m.list { 24. } else { 28. } - tabs::CELL_INSET))
}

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
            .child(
                img(crate::ntp::wallpaper(p.browser_theme, p.dark))
                    .size_full()
                    .rounded(px(m.corner))
                    .object_fit(ObjectFit::Cover),
            )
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
            .child(row_icon(c, row))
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

pub(crate) fn shortcuts(c: &Chrome) -> HashMap<TabId, String> {
    let tabs = c.state.view_tabs(c.window.id.as_str(), None);
    let groups = yukon_state::groups::group_index_arc(&c.state.groups);
    if tabs.iter().any(|t| {
        t.pin.is_some()
            || t.live_item.is_some()
            || c.state.hidden_empty_card(t)
            || groups.innermost.contains_key(&t.id)
            || c.state.split_of(t.id.as_str()).is_some()
    }) {
        return HashMap::new();
    }
    let mut keys = HashMap::new();
    for (ix, tab) in tabs.iter().take(8).enumerate() {
        if let Some(key) = hint(c.state, &format!("selectTab:{}", ix + 1)) {
            keys.insert(tab.id.clone(), key);
        }
    }
    if tabs.len() > 8
        && let Some(key) = hint(c.state, "selectLastTab")
    {
        keys.insert(tabs[tabs.len() - 1].id.clone(), key);
    }
    keys
}

fn card(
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
        tile.px(px(space::XL)).gap(px(space::XL)).map(|tile| {
            TabControl::backing(
                tile,
                if active {
                    Some(p.text.opacity(if p.surface_dark { 0.075 } else { 0.046 }))
                } else {
                    selected.then_some(p.tab_hover)
                },
            )
        })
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
                    .gap(px(9.))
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
                    row_icon(c, row)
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

fn columns(c: &Chrome) -> AnyElement {
    div()
        .flex()
        .items_center()
        .w_full()
        .flex_none()
        .h(px(26.))
        .px(px(space::XL))
        .text_size(px(type_size::body()))
        .text_color(c.p.text_secondary)
        .font_weight(FontWeight::MEDIUM)
        .border_b_1()
        .border_color(c.p.divider)
        .child(div().w(px(tabs::LIST_COLUMN)).child(t("Tab")))
        .child(div().flex_1().child(t("Site")))
        .child(div().mr(px(46.)).child(t("Tab shortcut")))
        .into_any_element()
}

pub(super) fn render(
    c: &Chrome,
    input: Entity<TextInput>,
    sections: &SectionList,
    selected: usize,
    needs_scroll: bool,
    revision: u64,
) -> AnyElement {
    let key = c.window.id.as_str();
    let p = c.p;
    let page = c.layout.page();
    let list = OPEN
        .with(|o| o.borrow().get(key).and_then(|s| s.list))
        .unwrap_or(p.browser_theme == BrowserTheme::Carbon);
    let count = sections
        .iter()
        .filter(|(name, _)| *name != "Recently Closed")
        .map(|(_, rows)| rows.len())
        .sum();
    let m = Overview::fit(p.browser_theme, page.w, page.h, list, count);
    let vkey = list_key(key);
    let scroll = virtual_list::owned_scroll_handle(vkey.clone(), key);
    let rows = lines(sections, m.columns);
    let item_key = |idx: usize| SharedString::from(format!("tabs-line:{idx}"));
    let current = rows.iter().position(|line| line.selected(selected));
    let hint_h = (page.h - m.top - 159.).max(1.);
    if needs_scroll {
        if let Some(index) = current {
            let top = rows[..index].iter().map(|line| line.height(m)).sum::<f32>();
            let measured = crate::scale::points(scroll.bounds().size.height);
            let viewport = if measured > 0. { measured } else { hint_h };
            if let Some(y) = virtual_list::scroll_target(
                top,
                rows[index].height(m) + tabs::CELL_INSET,
                -crate::scale::points(scroll.offset().y),
                viewport,
            ) {
                scroll.set_offset(point(gpui::px(0.), px(-y.max(0.))));
            }
        }
        OPEN.with(|state| {
            if let Some(search) = state.borrow_mut().get_mut(key) {
                search.needs_scroll = false;
            }
        });
    }
    let selected_row = current.map(item_key);
    let version = revision.rotate_left(32)
        ^ u64::from(m.row_height().to_bits())
        ^ (m.columns as u64).rotate_left(40);
    let keys = if list && m.width >= 420. {
        shortcuts(c)
    } else {
        HashMap::new()
    };
    let results =
        virtual_list(vkey, &scroll)
            .items_with(version, rows.len(), |idx| {
                VirtualItem::new(item_key(idx), rows[idx].height(m))
            })
            .viewport_hint(hint_h)
            .keep(selected_row)
            .render(|idx, _| match rows[idx] {
                Line::Section(label) => div()
                    .h(px(tabs::SECTION))
                    .flex()
                    .items_center()
                    .child(section_label(c, t(label)))
                    .into_any_element(),
                Line::Add => add_tile(c, m),
                Line::Results {
                    section,
                    first,
                    offset,
                    count,
                    add,
                } => {
                    let cells = &sections[section].1[offset..offset + count];
                    div()
                        .w_full()
                        .h(px(m.row_height()))
                        .flex()
                        .items_start()
                        .gap(px(tabs::GRID_GAP))
                        .when(m.list && !rows[idx].selected(selected), |line| {
                            line.border_b_1().border_color(p.divider)
                        })
                        .children(cells.iter().enumerate().map(|(j, row)| {
                            card(c, m, row, first + j, selected == first + j, &keys)
                        }))
                        .when(add, |line| line.child(add_tile(c, m)))
                        .into_any_element()
                }
            });
    let close_key = key.to_owned();
    let colors = p.browser_theme.colors(p.dark);
    let surface = if c.look.high_contrast {
        p.panel
    } else {
        hsla(colors.surface)
    };
    let empty = sections.iter().all(|(_, rows)| rows.is_empty());
    let margin = ((page.w - m.width) * 0.5).max(0.);
    div()
        .id("search-tabs-layer")
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            close(&close_key);
            window.refresh();
        })
        .child(
            div()
                .id("search-tabs")
                .debug_selector(|| "search-tabs".into())
                .absolute()
                .left(px(page.x))
                .top(px(page.y))
                .w(px(page.w))
                .h(px(page.h))
                .flex()
                .flex_col()
                .items_center()
                .overflow_hidden()
                .rounded(px(c.layout.page_corner_radius()))
                .bg(surface)
                .pt(px(m.top))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .w(px(m.width))
                        .flex()
                        .flex_col()
                        .flex_none()
                        .child(header(c, m, count, input))
                        .when(m.list && m.width >= 650., |block| block.child(columns(c))),
                )
                .child(
                    div()
                        .id("search-tabs-results")
                        .debug_selector(|| "search-tabs-results".into())
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .child(
                            div()
                                .w(px(m.width))
                                .ml(px(margin))
                                .pt(px(tabs::CELL_INSET))
                                .when(empty, |list| {
                                    list.child(
                                        div()
                                            .text_color(p.text_secondary)
                                            .mb(px(space::L))
                                            .child(t("No matching tabs")),
                                    )
                                })
                                .child(results),
                        ),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_chip_keeps_named_keys_and_non_mac_bindings_intact() {
        for (binding, display) in [
            ("⌘1", "⌘ 1"),
            ("⌃⇧⌘F", "⌃⇧⌘ F"),
            ("⌥Return", "⌥ Return"),
            ("⌘ +", "⌘ +"),
            ("Ctrl+Shift+1", "Ctrl+Shift+1"),
            ("F12", "F12"),
        ] {
            assert_eq!(shortcut_label(binding.to_owned()), display);
        }
    }

    fn row(n: usize) -> Row {
        Row {
            kind: RowKind::Tab {
                id: TabId::new(format!("t{n}")),
                current: n == 4,
                where_: None,
            },
            title: format!("Title {n}"),
            url: String::new(),
            favicon: None,
            icon: None,
        }
    }

    #[test]
    fn five_tabs_complete_the_second_row_with_a_single_new_tab_target() {
        let sections = [
            ("Open Tabs", (0..5).map(row).collect()),
            ("Recently Closed", Vec::new()),
        ];
        let plan = lines(&sections, 3);
        assert_eq!(initial_index(&sections), 4);
        assert_eq!(plan.len(), 2);
        assert!(matches!(
            plan[1],
            Line::Results {
                first: 3,
                count: 2,
                add: true,
                ..
            }
        ));
        assert!(plan[1].selected(4));
        assert_eq!(lines(&sections, 1).len(), 6);
    }

    #[test]
    fn every_search_row_stays_keyboard_reachable_in_every_layout() {
        for width in 1..=3 {
            for tabs in 0..=100 {
                let plan = lines(
                    &[
                        ("Open Tabs", (0..tabs).map(row).collect()),
                        ("Recently Closed", (0..4).map(row).collect()),
                    ],
                    width,
                );
                assert_eq!(
                    plan.iter()
                        .filter(|l| matches!(l, Line::Add | Line::Results { add: true, .. }))
                        .count(),
                    1
                );
                for i in 0..tabs + 4 {
                    assert_eq!(plan.iter().filter(|l| l.selected(i)).count(), 1);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn find_replaces_the_query_and_close_and_add_act_on_real_tabs(cx: &mut gpui::TestAppContext) {
        use crate::tests::support::Browser;
        use yukon_state::settings::SettingsPatch;
        let browser = Browser::open_themed(cx);
        browser.patch(cx, SettingsPatch::new().set("newTabOpens", "page"));
        let keep = browser.new_tab(cx, "https://keep.example/");
        let remove = browser.new_tab(cx, "https://remove.example/");
        let count = browser.tab_count();
        browser.keys(cx, "cmd-shift-a");
        browser.typed(cx, "keep");
        assert_eq!(query(browser.window.as_str()).as_deref(), Some("keep"));
        browser.keys(cx, "cmd-f");
        browser.typed(cx, "remove");
        assert_eq!(query(browser.window.as_str()).as_deref(), Some("remove"));
        browser.click(cx, "tabs-close:0");
        assert_eq!(browser.tab_count(), count - 1);
        assert!(browser.state().tab(remove.as_str()).is_none());
        assert!(browser.state().tab(keep.as_str()).is_some());
        if !is_open(browser.window.as_str()) {
            browser.keys(cx, "cmd-shift-a");
        }
        browser.click(cx, "tabs-add");
        assert!(!is_open(browser.window.as_str()));
        assert_eq!(browser.tab_count(), count);
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn theme_chooses_the_first_layout_and_both_views_use_the_existing_switcher(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::Browser;
        use yukon_state::settings::SettingsPatch;
        let browser = Browser::open_themed(cx);
        browser.new_tab(cx, "https://second.example/");
        let first = browser.state().view_tabs(browser.window.as_str(), None)[0]
            .id
            .clone();
        for theme in ["lagoon", "carbon", "canoe"] {
            browser.patch(cx, SettingsPatch::new().set("browserTheme", theme));
            browser.click(
                cx,
                if theme == "lagoon" {
                    "toolbar-tabs"
                } else {
                    "rail-overview"
                },
            );
            browser.drawn(cx, "search-tabs-results");
            assert_eq!(browser.bounds(cx, "tabs-new").is_none(), theme == "carbon");
            browser.click(
                cx,
                if theme == "carbon" {
                    "tabs-grid"
                } else {
                    "tabs-list"
                },
            );
            browser.drawn(cx, "search-row:0");
            browser.click(cx, "search-row:0");
            assert_eq!(browser.active(), first);
            assert!(!is_open(browser.window.as_str()));
        }
    }
}
