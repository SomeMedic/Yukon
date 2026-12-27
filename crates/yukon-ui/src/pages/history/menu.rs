use super::*;

pub const MANY_PAGES: &str = "That's a lot of pages.";

fn native_row_menu(count: usize) -> Vec<NativeMenuItem> {
    use crate::bookmarks_bar::native;
    let mut items = if count > 1 {
        native::open_all_items(count, Some(count), true)
    } else {
        native::open_link_items(true)
    };
    items.push(NativeMenuItem::separator());
    items.extend(native::copy_link_items(count));
    if count <= 1 {
        items.push(NativeMenuItem::command(
            "more",
            "More from This Site",
            "magnifyingglass",
        ));
    }
    items.push(NativeMenuItem::separator());
    let remove = if count > 1 {
        crate::i18n::tf(
            "Remove {count} Pages from History…",
            &[("count", &count.to_string())],
        )
    } else {
        crate::i18n::t("Remove from History").to_owned()
    };
    items.push(NativeMenuItem::new("remove", remove, "trash"));
    items
}

pub fn row_menu_choice(id: &str) -> Option<RowMenuItem> {
    Some(match id {
        "tab" => RowMenuItem::OpenInNewTab,
        "split" => RowMenuItem::OpenInSplitView,
        "window" => RowMenuItem::OpenInNewWindow,
        "incognito" => RowMenuItem::OpenInIncognitoWindow,
        "openAll" => RowMenuItem::OpenAllInNewTabs,
        "openAllWindow" => RowMenuItem::OpenAllInNewWindow,
        "openAllIncognito" => RowMenuItem::OpenAllInIncognitoWindow,
        "copy" => RowMenuItem::CopyLink,
        "copyMarkdown" => RowMenuItem::CopyLinkAsMarkdown,
        "more" => RowMenuItem::MoreFromThisSite,
        "remove" => RowMenuItem::Remove,
        _ => return None,
    })
}

pub(super) fn open_row_menu(
    ctx: &Ctx,
    url: &str,
    title: &str,
    at: Point<Pixels>,
    alternate: bool,
    cx: &mut App,
) {
    let links = ctx.ui.read(cx).menu_targets(url, title);
    let menu = RowMenu {
        at,
        links,
        alternate,
        open_in: false,
    };
    if let Some(answer) = ctx.host.show_menu(native_row_menu(menu.links.len())) {
        let run = ctx.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            if let Ok(Some(choice)) = answer.await
                && let Some(item) = row_menu_choice(&choice)
            {
                cx.update(|cx| run_menu_item(&run, &menu, &item, cx));
            }
        })
        .detach();
        return;
    }
    ctx.ui.update(cx, |ui, cx| {
        ui.menu = Some(menu);
        cx.notify();
    });
}

fn close_menu(ctx: &Ctx, cx: &mut App) {
    ctx.ui.update(cx, |ui, cx| {
        ui.menu = None;
        cx.notify();
    });
}

fn run_menu_item(ctx: &Ctx, menu: &RowMenu, item: &RowMenuItem, cx: &mut App) {
    let urls: Vec<String> = menu.links.iter().map(|(url, _)| url.clone()).collect();
    let first = urls.first().cloned().unwrap_or_default();
    close_menu(ctx, cx);
    match item {
        RowMenuItem::OpenInNewTab => ctx.open(&first, OpenMode::Foreground),
        RowMenuItem::OpenInSplitView => ctx.open(&first, OpenMode::Split),
        RowMenuItem::OpenInNewWindow => ctx.open(&first, OpenMode::Window),
        RowMenuItem::OpenInIncognitoWindow => ctx.open(&first, OpenMode::Incognito),
        RowMenuItem::OpenAllInNewTabs => open_links(
            Arc::clone(&ctx.host),
            ctx.window.clone(),
            urls,
            OpenAllMode::Tabs,
            MANY_PAGES,
            cx,
        ),
        RowMenuItem::OpenAllInNewWindow => open_links(
            Arc::clone(&ctx.host),
            ctx.window.clone(),
            urls,
            OpenAllMode::Window,
            MANY_PAGES,
            cx,
        ),
        RowMenuItem::OpenAllInIncognitoWindow => open_links(
            Arc::clone(&ctx.host),
            ctx.window.clone(),
            urls,
            OpenAllMode::Incognito,
            MANY_PAGES,
            cx,
        ),
        RowMenuItem::CopyLink | RowMenuItem::CopyLinkAsMarkdown => {
            let markdown = *item == RowMenuItem::CopyLinkAsMarkdown;
            crate::bookmarks_bar::copy_links(&menu.links, markdown, cx)
        }
        RowMenuItem::MoreFromThisSite => {
            let host = host_label(&first);
            let search = ctx.ui.read(cx).search.clone();
            search.update(cx, |input, cx| input.set_text(host, false, cx));
        }
        RowMenuItem::Remove if urls.len() > 1 => ctx.remove_after_asking(urls, cx),
        RowMenuItem::Remove => ctx.remove(urls, cx),
    }
}

pub(super) fn row_menu(ctx: &Ctx, menu: RowMenu) -> AnyElement {
    let p = ctx.p;
    let sections = history_row_menu(menu.links.len(), menu.alternate);
    let single = menu.links.len() == 1;
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut open_in_index = 0;
    for (section_at, section) in sections.iter().enumerate() {
        if section_at > 0 {
            rows.push(separator(&p).into_any_element());
        }
        for (item, title) in section {
            if single
                && matches!(
                    item,
                    RowMenuItem::OpenInNewWindow | RowMenuItem::OpenInIncognitoWindow
                )
            {
                continue;
            }
            let glyph = match item {
                RowMenuItem::OpenInNewTab | RowMenuItem::OpenAllInNewTabs => Icon::Plus,
                RowMenuItem::OpenInSplitView => Icon::Split,
                RowMenuItem::OpenInNewWindow | RowMenuItem::OpenAllInNewWindow => Icon::Plus,
                RowMenuItem::OpenInIncognitoWindow | RowMenuItem::OpenAllInIncognitoWindow => {
                    Icon::Incognito
                }
                RowMenuItem::CopyLink | RowMenuItem::CopyLinkAsMarkdown => Icon::Link,
                RowMenuItem::MoreFromThisSite => Icon::Search,
                RowMenuItem::Remove => Icon::Trash,
            };
            let run = ctx.clone();
            let chosen = item.clone();
            let shown = menu.clone();
            rows.push(
                MenuRow::new(
                    SharedString::from(format!("history-menu-{item:?}")),
                    title.clone(),
                    &p,
                )
                .icon(glyph)
                .on_click(move |_, _, cx| run_menu_item(&run, &shown, &chosen, cx))
                .into_any_element(),
            );
            if single && *item == RowMenuItem::OpenInSplitView {
                open_in_index = rows.len();
                let toggle = ctx.clone();
                rows.push(
                    MenuRow::new("history-menu-open-in", "Open in", &p)
                        .icon(Icon::Split)
                        .trailing("›")
                        .on_click(move |_, _, cx| {
                            toggle.ui.update(cx, |ui, cx| {
                                if let Some(menu) = ui.menu.as_mut() {
                                    menu.open_in = !menu.open_in;
                                }
                                cx.notify();
                            })
                        })
                        .into_any_element(),
                );
            }
        }
    }
    let at = menu.at;
    let submenu = (single && menu.open_in).then(|| {
        let window_run = ctx.clone();
        let window_menu = menu.clone();
        let private_run = ctx.clone();
        let private_menu = menu.clone();
        let offset = panel::LIST_PADDING + panel::ROW_HEIGHT * open_in_index as f32;
        deferred(
            anchored()
                .position(Point {
                    x: at.x + px(MENU_WIDTH - 4.),
                    y: at.y + px(offset),
                })
                .snap_to_window_with_margin(px(panel::POPOVER_MARGIN))
                .child(
                    popover("history-submenu", p.glass, 200., &p)
                        .debug_selector(|| "history-submenu".into())
                        .occlude()
                        .child(
                            MenuRow::new("history-menu-window", "New Window", &p)
                                .icon(Icon::Plus)
                                .on_click(move |_, _, cx| {
                                    run_menu_item(
                                        &window_run,
                                        &window_menu,
                                        &RowMenuItem::OpenInNewWindow,
                                        cx,
                                    )
                                }),
                        )
                        .child(
                            MenuRow::new("history-menu-incognito", "Incognito Window", &p)
                                .icon(Icon::Incognito)
                                .on_click(move |_, _, cx| {
                                    run_menu_item(
                                        &private_run,
                                        &private_menu,
                                        &RowMenuItem::OpenInIncognitoWindow,
                                        cx,
                                    )
                                }),
                        ),
                ),
        )
        .with_priority(crate::window::overlay_layers::MODAL_PRIORITY)
    });
    let dismiss = ctx.clone();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .id("history-menu-dismiss")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| close_menu(&dismiss, cx)),
        )
        .child(
            deferred(
                anchored()
                    .position(at)
                    .snap_to_window_with_margin(px(panel::POPOVER_MARGIN))
                    .child(
                        popover("history-menu", p.glass, MENU_WIDTH, &p)
                            .debug_selector(|| "history-menu".into())
                            .occlude()
                            .children(rows),
                    ),
            )
            .with_priority(crate::window::overlay_layers::POPOVER_PRIORITY),
        )
        .children(submenu)
        .into_any_element()
}
