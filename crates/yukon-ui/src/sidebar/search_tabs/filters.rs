use super::*;
use crate::i18n::t;
use crate::primitives::controls::IconButton;
use crate::primitives::tokens::radius;
use gpui::Div;
use yukon_state::tab_search::TabFilter;

pub(super) fn matching_rows(
    query: &TabQuery,
    state: &BrowserState,
    window: &str,
    open: &[Row],
) -> Vec<Row> {
    let ids = open.iter().filter_map(|row| match &row.kind {
        RowKind::Tab { id, .. } => Some(id),
        RowKind::Closed { .. } => None,
    });
    let visible = query.matching(state, window, ids);
    let matches = open
        .iter()
        .filter(|row| matches!(&row.kind, RowKind::Tab { id, .. } if visible.contains(id)));
    if query.text.is_empty() {
        matches.cloned().collect()
    } else {
        rank_rows(&query.text, matches, None)
    }
}

pub(super) fn buttons(c: &Chrome, input: &Entity<TextInput>, query: &str) -> Div {
    let active = TabQuery::parse(query);
    let russian = crate::i18n::active() == crate::i18n::Locale::Russian;
    let p = c.p;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(space::XS))
        .children(TabFilter::ALL.into_iter().map(|filter| {
            let (id, glyph, label) = match filter {
                TabFilter::Audio => ("tabs-filter-audio", Icon::Speaker, t("Playing audio")),
                TabFilter::Duplicates => (
                    "tabs-filter-duplicates",
                    Icon::RectangleStack,
                    t("Duplicate tabs"),
                ),
                TabFilter::Pinned => ("tabs-filter-pinned", Icon::Pin, t("Pinned tabs")),
                TabFilter::Sleeping => (
                    "tabs-filter-sleeping",
                    Icon::MoonStarsFill,
                    t("Sleeping tabs"),
                ),
            };
            let key = c.window.id.as_str().to_owned();
            let input = input.clone();
            let selected = active.as_ref().is_some_and(|q| q.includes(filter));
            IconButton::new(id, glyph, p)
                .selector(id)
                .square(28., radius::toolbar())
                .glyph(15.)
                .color(if selected { p.accent } else { p.text_secondary })
                .toggled(selected.then_some(p.accent.opacity(0.14)))
                .label(label)
                .tooltip(format!("{label} · {}", filter.token(russian)), p)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let next = filter.toggle(input.read(cx).text(), russian);
                    input.update(cx, |field, cx| field.set_text(&next, false, cx));
                    update_query(&key, next);
                    focus_input(&input, window, cx);
                    window.refresh();
                })
        }))
}
