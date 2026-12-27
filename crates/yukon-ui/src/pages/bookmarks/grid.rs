use super::*;
use crate::pages::shell;
use crate::primitives::favicon::Favicon;
use gpui::{FontWeight, ObjectFit, img};
use yukon_theme::layout::library;

pub(super) fn initial_folder(tree: &BookmarkTree) -> BookmarkId {
    let bar = tree.bar();
    let root = if tree.children(bar.as_str()).is_empty() {
        tree.other()
    } else {
        bar.clone()
    };
    let children = tree.children(root.as_str());
    if children.is_empty() {
        return bar;
    }
    if children
        .iter()
        .all(|child| matches!(tree.get(child.as_str()), Some(BookmarkNode::Folder { .. })))
    {
        return children[0].clone();
    }
    root
}

fn chips(tree: &BookmarkTree, current: Option<&BookmarkId>) -> Vec<BookmarkId> {
    let mut folders = Vec::new();
    for root in [tree.bar(), tree.other()] {
        let children = tree.children(root.as_str());
        if current == Some(&root)
            || children
                .iter()
                .any(|child| matches!(tree.get(child.as_str()), Some(BookmarkNode::Url { .. })))
        {
            folders.push(root.clone());
        }
        for child in children {
            if matches!(tree.get(child.as_str()), Some(BookmarkNode::Folder { .. })) {
                folders.push(child.clone());
                if folders.len() >= 8 {
                    break;
                }
            }
        }
    }
    if let Some(id) = current {
        if let Some(parent) = tree.get(id.as_str()).and_then(|node| node.parent())
            && parent != &tree.bar()
            && parent != &tree.other()
            && !folders.contains(parent)
        {
            folders.push(parent.clone());
        }
        if !folders.contains(id) {
            folders.push(id.clone());
        }
    }
    folders
}

fn folder_button(
    ctx: &PageCtx,
    id: Option<BookmarkId>,
    label: SharedString,
    active: bool,
) -> AnyElement {
    let p = ctx.p;
    let open = ctx.clone();
    let ink = PushButton::library_chip_ink(active, &p);
    let key = SharedString::from(format!(
        "bookmarks-folder:{}",
        id.as_ref().map_or("all", |id| id.as_str())
    ));
    let folder = id.clone();
    let shown = label.clone();
    let probe = CoverProbe::default();
    PushButton::library_chip(key, label.clone(), active, &p, move |_, _, cx| {
        if let Some(id) = &folder {
            open.open_folder(id.clone(), cx);
        } else {
            open.search
                .update(cx, |input, cx| input.set_text("", false, cx));
            open.ui.update(cx, |ui, cx| {
                ui.selection.clear();
                ui.query_seen.clear();
                ui.all_folders = true;
                ui.drop = None;
                cx.notify();
            });
        }
    })
    .debug_selector(move || format!("bookmarks-folder:{shown}"))
    .when_some(id, |button, id| {
        aims_drops(button, ctx, Target::Folder(id), &probe)
            .child(probe.marker())
            .child(crate::bookmarks_bar::sf(
                ctx.host.as_ref(),
                if active { "folder.fill" } else { "folder" },
                library::ACTION_ICON,
                library::FOLDER_FRAME,
                ink,
            ))
    })
    .child(
        div()
            .max_w(px(library::COVER_HEIGHT))
            .truncate()
            .child(label),
    )
    .into_any_element()
}

fn switcher(ctx: &PageCtx, list: bool) -> gpui::Div {
    let mut row = div().flex_none().flex().items_center().gap(px(space::XS));
    for (id, icon, title, mode) in [
        ("bookmarks-grid-mode", Icon::Grid, "Grid View", false),
        ("bookmarks-list-mode", Icon::ListBullet, "List View", true),
    ] {
        let p = ctx.p;
        let ui = ctx.ui.clone();
        row = row.child(
            IconButton::new(id, icon, &p)
                .selector(id)
                .size(yukon_theme::tokens::icon_button::L)
                .glyph(library::HISTORY_CHECK)
                .color(if mode == list {
                    p.accent
                } else {
                    p.text_secondary
                })
                .symbol(
                    ctx.host.clone(),
                    if mode {
                        "list.bullet"
                    } else if !list {
                        "square.grid.2x2.fill"
                    } else {
                        "square.grid.2x2"
                    },
                )
                .tooltip(crate::i18n::t(title), &p)
                .on_click(move |_, _, cx| {
                    ui.update(cx, |ui, cx| {
                        if ui.list_mode == mode {
                            return;
                        }
                        ui.list_mode = mode;
                        ui.menu = None;
                        ui.drop = None;
                        if ui.all_folders {
                            ui.selection.clear();
                            ui.all_folders = false;
                        }
                        cx.notify();
                    })
                }),
        );
    }
    row
}

pub(super) fn list_toolbar(ctx: &PageCtx) -> AnyElement {
    shell::board_frame()
        .flex_none()
        .pb(px(space::M))
        .child(
            shell::board()
                .flex()
                .justify_end()
                .child(switcher(ctx, true)),
        )
        .into_any_element()
}

pub(super) fn board(ctx: &PageCtx, view: &ListView) -> AnyElement {
    let mut shortcuts = div()
        .id("bookmarks-folders")
        .flex_1()
        .min_w_0()
        .flex()
        .gap(px(library::CHIP_SPACE))
        .overflow_x_scroll();
    if let Some(tree) = view.tree {
        for id in chips(tree, view.state.folder.as_ref()) {
            if let Some(node) = tree.get(id.as_str()) {
                let selected = !view.searching
                    && !view.state.all_folders
                    && view.state.folder.as_ref() == Some(&id);
                shortcuts = shortcuts.child(folder_button(
                    ctx,
                    Some(id),
                    node.label().to_owned().into(),
                    selected,
                ));
            }
        }
    }
    let shortcuts = shortcuts.child(folder_button(
        ctx,
        None,
        crate::i18n::t("All Bookmarks").into(),
        view.state.all_folders && !view.searching,
    ));
    let body = match view.tree.filter(|_| !view.listing.ids.is_empty()) {
        Some(tree) => cards(ctx, tree, view),
        None => list::empty_state(
            if view.searching {
                Icon::Search
            } else {
                Icon::Bookmark
            },
            crate::i18n::t(if view.searching {
                "No search results found"
            } else {
                "This folder is empty"
            }),
            None,
            &ctx.p,
        )
        .size_full()
        .into_any_element(),
    };
    shell::board_frame()
        .min_h_0()
        .flex_1()
        .child(
            shell::board()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(library::CHIP_SPACE))
                        .pb(px(library::GRID_TOP))
                        .child(shortcuts)
                        .child(switcher(ctx, false)),
                )
                .child(div().flex_1().min_h_0().child(body)),
        )
        .into_any_element()
}

fn cards(ctx: &PageCtx, tree: &BookmarkTree, view: &ListView) -> AnyElement {
    let listed = &view.listing.ids;
    let width = view.state.grid_width;
    let columns = library::columns(width);
    let card_width = (width - (columns - 1) as f32 * library::GRID_SPACE) / columns as f32;
    let key = format!("bookmarks-cards:{}:{columns}", ctx.tab);
    let scroll = virtual_list::owned_scroll_handle(key.clone(), ctx.window.as_str());
    let ui = ctx.ui.clone();
    let measure = gpui::canvas(
        move |bounds, _, cx| {
            let width = crate::scale::points(bounds.size.width);
            ui.update(cx, |ui, cx| {
                if library::columns(ui.grid_width) != library::columns(width) {
                    cx.notify()
                }
                ui.grid_width = width;
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();
    let keys = ctx.clone();
    let ids = Rc::clone(listed);
    div()
        .id("bookmarks-list")
        .debug_selector(|| "bookmarks-list".into())
        .track_focus(&view.state.focus)
        .relative()
        .size_full()
        .on_key_down(move |event, _, cx| list_key(&keys, &ids, event, cx))
        .child(measure)
        .child(
            div()
                .id("bookmark-cards")
                .debug_selector(|| "bookmark-cards".into())
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    virtual_list(key, &scroll)
                        .items_with(
                            view.listing.revision,
                            listed.len().div_ceil(columns),
                            |ix| {
                                VirtualItem::new(item_key(&listed[ix * columns]), library::GRID_ROW)
                            },
                        )
                        .small_list_rows(0)
                        .render(|ix, _| {
                            let mut line = div()
                                .w_full()
                                .h(px(library::GRID_ROW))
                                .flex()
                                .gap(px(library::GRID_SPACE));
                            for index in ix * columns..(ix + 1) * columns {
                                let row = listed.get(index).and_then(|id| {
                                    row_data(
                                        tree,
                                        id,
                                        index,
                                        listed.len(),
                                        &view.state.selection,
                                        view.state.drop.as_ref(),
                                        view.searching,
                                    )
                                });
                                line = if let Some(row) = row {
                                    line.child(bookmark_row(ctx, &row, listed, card_width, true))
                                } else {
                                    line.child(div().flex_1().min_w_0())
                                };
                            }
                            line.into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

fn preview(ctx: &PageCtx, url: &str) -> Option<Arc<gpui::Image>> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    let state = ctx.host.store().snapshot();
    let window = state.window(ctx.window.as_str())?;
    if window.kind == yukon_state::windows::WindowKind::Incognito
        || window.profile_id != ctx.profile
        || window.profile_id.is_incognito()
    {
        return None;
    }
    let matching = window.tab_ids.iter().find(|id| {
        state
            .tab(id.as_str())
            .is_some_and(|tab| tab.profile_id == ctx.profile && tab.url == url)
    })?;
    ctx.host.tab_preview(matching, false)
}

pub(super) fn cover(ctx: &PageCtx, row: &RowData, favicon: Option<&Favicon>) -> AnyElement {
    let p = ctx.p;
    let radius = library::tile_radius(p.browser_theme);
    let image = row.url.as_deref().and_then(|url| preview(ctx, url));
    let mut tile = div()
        .debug_selector({
            let index = row.index;
            move || format!("bookmark-cover-{index}")
        })
        .w_full()
        .h(px(library::COVER_HEIGHT))
        .flex_none()
        .rounded(px(radius))
        .bg(p.panel)
        .overflow_hidden()
        .flex()
        .justify_center()
        .items_center()
        .when(row.selected || row.highlighted, |tile| {
            tile.border_2().border_color(p.accent)
        });
    if let Some(image) = image {
        tile = tile.child(
            img(image)
                .size_full()
                .rounded(px(radius))
                .object_fit(ObjectFit::Cover),
        );
    } else {
        let fallback = match favicon {
            Some(shown) => render_favicon(shown, library::FILE_ICON, &p),
            None => crate::bookmarks_bar::sf(
                ctx.host.as_ref(),
                "folder.fill",
                library::FILE_ICON,
                library::FILE_ICON + library::CHIP_SPACE,
                p.accent,
            ),
        };
        tile = tile.child(fallback);
    }
    tile.into_any_element()
}

pub(super) fn caption(row: &RowData, p: &Palette, more: IconButton) -> AnyElement {
    div()
        .w_full()
        .h(px(library::LABEL_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .pl(px(library::TILE_PADDING))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(
                    div()
                        .truncate()
                        .text_size(px(library::MAIN_TEXT))
                        .line_height(px(library::FILE_SPACE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(row.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(library::DETAIL))
                        .line_height(px(library::MAIN_TEXT))
                        .text_color(p.text_secondary)
                        .child(row.detail.clone()),
                ),
        )
        .child(more)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::ids::IdGen;

    #[test]
    fn saved_grid_keeps_sparse_rows_aligned_and_collapses_in_split_panes() {
        for (width, columns) in [
            (970., 3),
            (932., 3),
            (659., 2),
            (420., 2),
            (419., 1),
            (260., 1),
        ] {
            assert_eq!(library::columns(width), columns);
            for count in 1usize..40 {
                let indices = (0..count.div_ceil(columns))
                    .flat_map(|r| r * columns..((r + 1) * columns).min(count))
                    .collect::<Vec<_>>();
                assert_eq!(indices, (0..count).collect::<Vec<_>>());
            }
        }
        assert_eq!(library::COVER_HEIGHT, 151.);
        assert_eq!(library::GRID_ROW - library::CARD_HEIGHT, 24.);
    }

    #[gpui::test]
    fn a_long_caption_keeps_its_menu_at_the_cover_edge_and_view_switches_separate(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::tests::support::{Browser, active_profile};

        let browser = Browser::open_themed(cx);
        edits::add_url_to_bar(
            browser.host.store(),
            &active_profile(&browser),
            &"Long saved page title ".repeat(10),
            "https://example.test/article",
        )
        .unwrap();
        browser.new_tab(cx, "yukon://bookmarks");
        for width in [724., 1360.] {
            browser
                .visual(cx)
                .simulate_resize(gpui::size(gpui::px(width), gpui::px(852.)));
            browser.redraw(cx);
            let cover = browser.drawn(cx, "bookmark-cover-0");
            let menu = browser.drawn(cx, "bookmark-more-0");
            let grid = browser.drawn(cx, "bookmarks-grid-mode");
            let list = browser.drawn(cx, "bookmarks-list-mode");
            assert!((menu.right() - cover.right()).abs() <= px(0.5));
            assert!(menu.top() >= cover.bottom());
            assert!(list.left() - grid.right() >= px(space::XS));
        }
    }

    #[test]
    fn folders_open_the_first_collection_without_losing_unfiled_links_or_nested_folders() {
        let ids = IdGen::with_launch("collections");
        let mut tree = BookmarkTree::new("p", 0);
        let bar = tree.bar();
        let other = tree.other();
        assert_eq!(initial_folder(&tree), bar);
        let trip = tree.add_folder(&ids, &bar, None, "Trip", 0).unwrap();
        let work = tree.add_folder(&ids, &bar, None, "Work", 0).unwrap();
        let child = tree.add_folder(&ids, &trip, None, "Lakes", 0).unwrap();
        assert_eq!(initial_folder(&tree), trip);
        assert_eq!(
            chips(&tree, Some(&child)),
            vec![trip.clone(), work.clone(), child]
        );
        tree.add_url(&ids, &other, None, "Book", "https://book.example/", 0)
            .unwrap();
        tree.add_url(&ids, &bar, None, "Site", "https://site.example/", 0)
            .unwrap();
        assert_eq!(initial_folder(&tree), bar);
        assert_eq!(chips(&tree, Some(&bar)), vec![bar, trip, work, other]);
    }
}
