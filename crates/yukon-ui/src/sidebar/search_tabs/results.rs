use super::*;
use crate::primitives::fade_label::fade_label;

pub(super) fn section_label(c: &Chrome, title: &'static str) -> AnyElement {
    crate::primitives::controls::section_label(title, c.p)
        .inset(LABEL_INSET)
        .spacing(LABEL_PAD, LABEL_PAD)
        .into_any_element()
}

pub(super) fn row_icon(c: &Chrome, row: &Row) -> AnyElement {
    if let RowKind::Closed {
        group: Some(color), ..
    } = &row.kind
    {
        let tint = crate::sidebar::group_list::folder_art::group_tint(*color)
            .map(crate::primitives::theme_bridge::hsla)
            .unwrap_or(c.p.icon);
        return div()
            .flex_none()
            .size(px(16.0))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(Icon::Folder, 14.0, tint))
            .into_any_element();
    }
    let favicon = crate::primitives::favicon::favicon_of(
        &row.url,
        row.favicon.as_deref(),
        row.icon.as_deref(),
        &row.title,
    );
    let favicon = c.resolve_page_favicon(favicon, &row.url, &c.window.profile_id);
    crate::sidebar::row_look::visible_mark(&favicon, space::XL, c.p, c.p.dark)
        .unwrap_or_else(|| crate::primitives::favicon::render_favicon(&favicon, space::XL, c.p))
}

pub(super) fn result_row(c: &Chrome, row: &Row, index: usize, selected: bool) -> AnyElement {
    let p = *c.p;
    let key = c.window.id.as_str().to_owned();
    let msg = chosen_msg(row, &c.window.id);
    let emit = c.emit.clone();
    let click_key = key.clone();
    let url = (!row.url.is_empty()).then(|| format!("— {}", display_url(&row.url)));
    let pick = select(key, index);
    crate::primitives::list::ListRow::new(SharedString::from(format!("search-row:{index}")), &p)
        .label(row.title.clone())
        .selected(selected)
        .on_click(move |_, window, cx| {
            close(&click_key);
            emit.send(msg.clone(), window, cx);
            window.refresh();
        })
        .on_hover(move |hovered, window, cx| pick(&hovered, window, cx))
        .debug_selector(move || format!("search-row:{index}"))
        .h(px(ROW))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(row_icon(c, row))
        .child(
            div()
                .ml(px(TITLE_LEAD))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_grow(3.0)
                        .flex_basis(px(0.0))
                        .min_w_0()
                        .h(px(19.0))
                        .flex()
                        .child(fade_label(row.title.clone(), p.text, title_size())),
                )
                .when_some(url, |this, url| {
                    this.child(
                        div()
                            .flex_grow(2.0)
                            .flex_basis(px(0.0))
                            .min_w_0()
                            .ml(px(URL_GAP))
                            .h(px(19.0))
                            .flex()
                            .child(fade_label(url, p.text_secondary, title_size())),
                    )
                }),
        )
        .when_some(row.detail(), |this, detail| {
            this.child(
                div()
                    .flex_none()
                    .text_size(px(crate::primitives::tokens::type_size::small()))
                    .text_color(p.text_tertiary)
                    .child(SharedString::from(detail)),
            )
        })
        .when(matches!(row.kind, RowKind::Closed { .. }), |this| {
            this.child(
                div()
                    .flex_none()
                    .size(px(16.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::History, 12.0, p.text_tertiary)),
            )
        })
        .into_any_element()
}
