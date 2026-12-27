use super::*;
use crate::bookmarks_bar::{self, Panel};
use crate::scale::points;
use yukon_state::BookmarkId;
use yukon_state::bookmarks::BookmarkTree;

fn collection_ids(tree: &BookmarkTree) -> Vec<BookmarkId> {
    let roots = [tree.bar(), tree.other()];
    let mut folders = roots
        .iter()
        .flat_map(|root| tree.children(root.as_str()))
        .filter(|id| tree.is_folder(id.as_str()))
        .take(2)
        .cloned()
        .collect::<Vec<_>>();
    let missing = 2 - folders.len();
    folders.extend(roots.into_iter().take(missing));
    folders
}

fn collection_row(
    c: &Chrome,
    bar: &BarCtx,
    tree: &BookmarkTree,
    parent: BookmarkId,
    index: usize,
) -> Option<AnyElement> {
    let folder = tree.get(parent.as_str())?;
    let title = if parent == tree.bar() {
        t("Bookmarks Bar")
    } else if parent == tree.other() {
        t("Other Bookmarks")
    } else {
        folder.label()
    }
    .to_owned();
    let count = tree.children(parent.as_str()).len().to_string();
    let glyph = if index == 0 {
        Icon::Folder
    } else {
        Icon::Bookmark
    };
    let ui = bar.ui.clone();
    let key = bookmarks_bar::panel_key(&parent, 0);
    let row = TabControl::action(
        tab_row::row_id("lagoon-bookmark-folder", parent.as_str()),
        title.clone(),
        FOLDER_HEIGHT,
        ROW_CORNER,
    );
    Some(
        TabControl::interactive(row, c.p)
            .flex_none()
            .px(px(INSET))
            .gap(px(space::ML))
            .child(
                div()
                    .flex_none()
                    .w(px(ROW_ICON_BOX))
                    .flex()
                    .justify_center()
                    .child(icon(glyph, space::XL, c.p.text)),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(c.points(ROW_TEXT)))
                    .child(SharedString::from(title)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(c.points(SECTION_TEXT)))
                    .text_color(c.p.text_secondary)
                    .child(count),
            )
            .on_click(move |event, _, cx| {
                let anchor = bookmarks_bar::fit::Rect {
                    x: EDGE + INSET,
                    y: points(event.position().y),
                    w: INNER,
                    h: 0.,
                };
                ui.update(cx, |ui, cx| {
                    ui.toggle_panel(Panel {
                        key: key.clone(),
                        parent: parent.clone(),
                        from: 0,
                        anchor,
                        level: 0,
                    });
                    cx.notify();
                });
            })
            .into_any_element(),
    )
}

pub(super) fn render(c: &Chrome, bar: &BarCtx) -> AnyElement {
    let tree = c.state.bookmarks_of(&bar.profile);
    let opener = bar.clone();
    let button = IconButton::new("lagoon-new-folder", Icon::FolderBadgePlus, c.p)
        .glyph(15.)
        .label(t("New Folder"))
        .tooltip(t("New Folder"), c.p)
        .on_click(move |_, window, cx| {
            if let Some(tree) = opener.tree() {
                bookmarks_bar::dialog::prompt_new_folder(&opener, tree.bar(), None, None, cx);
            } else {
                opener
                    .emit
                    .send(Msg::command(Command::ManageBookmarks.id()), window, cx);
            }
        });
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(heading(c, "Collections", button).mb(px(SECTION_GAP)))
        .when_some(tree, |el, tree| {
            el.children(
                collection_ids(tree)
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, id)| collection_row(c, bar, tree, id, index)),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::ids::IdGen;

    #[test]
    fn collections_use_roots_until_user_folders_are_available() {
        let ids = IdGen::new(0);
        let mut tree = BookmarkTree::new("personal", 0);
        let (bar, other) = (tree.bar(), tree.other());
        tree.add_url(&ids, &bar, None, "Example", "https://example.org", 0)
            .unwrap();
        assert_eq!(collection_ids(&tree), [bar.clone(), other.clone()]);
        let first = tree.add_folder(&ids, &bar, None, "Projects", 0).unwrap();
        tree.add_folder(&ids, &first, None, "Nested", 0).unwrap();
        assert_eq!(collection_ids(&tree), [first.clone(), bar.clone()]);
        let second = tree.add_folder(&ids, &other, None, "Reading", 0).unwrap();
        tree.add_folder(&ids, &other, None, "Archive", 0).unwrap();
        assert_eq!(collection_ids(&tree), [first, second]);
    }
}
