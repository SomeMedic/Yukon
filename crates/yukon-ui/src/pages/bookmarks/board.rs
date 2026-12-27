use super::*;

pub(super) fn list_card(
    ctx: &PageCtx,
    view: ListView,
    query: &str,
    folder_title: &str,
    folder: Option<BookmarkId>,
) -> AnyElement {
    let p = ctx.p;
    let searching = view.searching;
    let empty = view.listing.ids.is_empty();
    let title = if searching {
        crate::i18n::tf("Results for “{query}”", &[("query", query.trim())])
    } else {
        folder_title.to_owned()
    };
    let open_all = (!searching).then_some(folder).flatten().map(|folder| {
        let opener = ctx.clone();
        PushButton::new("bookmarks-open-all", "Open All", &p)
            .disabled(empty)
            .on_click(move |_, window, cx| {
                let links: Vec<String> = opener
                    .tree()
                    .map(|tree| {
                        edits::folder_links(&tree, folder.as_str())
                            .into_iter()
                            .map(|(url, _)| url)
                            .collect()
                    })
                    .unwrap_or_default();
                let _ = window;
                opener.open_links(links, OpenAll::Tabs, model::FOLDER_MANY, cx);
            })
    });
    let body = match view.tree.filter(|_| !empty) {
        None => {
            let (glyph, text) = if searching {
                ("magnifyingglass", "No search results found")
            } else {
                ("bookmark", "This folder is empty")
            };
            crate::primitives::list::empty_state_with(
                crate::bookmarks_bar::sf(
                    ctx.host.as_ref(),
                    glyph,
                    crate::primitives::tokens::empty_state::ICON,
                    crate::primitives::tokens::empty_state::ICON_BOX,
                    p.text_tertiary,
                ),
                text,
                None,
                &p,
            )
            .size_full()
            .into_any_element()
        }
        Some(tree) => rows_view(ctx, tree, &view),
    };
    crate::primitives::list::group_box(&p)
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .h(px(model::HEADER_HEIGHT))
                .px(px(space::XL))
                .flex()
                .items_center()
                .gap(px(space::M))
                .child(
                    TextRole::Label
                        .apply(div())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.text)
                        .child(title),
                )
                .children(open_all),
        )
        .child(crate::primitives::shapes::Divider::horizontal(&p).thick())
        .child(div().flex_1().min_h_0().child(body))
        .into_any_element()
}

pub(super) fn undo_toast(ctx: &PageCtx, count: usize) -> AnyElement {
    let p = ctx.p;
    let undo = ctx.clone();
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(space::XXXL))
        .flex()
        .justify_center()
        .child(
            crate::primitives::toasts::toast_card(
                &p,
                if count == 1 {
                    crate::i18n::t("1 item deleted").to_owned()
                } else {
                    crate::i18n::tf("{count} items deleted", &[("count", &count.to_string())])
                },
                None,
                None,
                None,
                vec![
                    div()
                        .debug_selector(|| "bookmarks-undo-action".into())
                        .child(
                            PushButton::new("bookmarks-undo-action", "Undo", &p)
                                .on_click(move |_, _, cx| undo.undo(cx)),
                        )
                        .into_any_element(),
                ],
            )
            .debug_selector(|| "bookmarks-undo".into()),
        )
        .into_any_element()
}
