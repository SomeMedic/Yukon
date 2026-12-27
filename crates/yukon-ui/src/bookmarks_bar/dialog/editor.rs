use gpui::{App, Window};
use yukon_state::BookmarkId;
use yukon_state::bookmarks::{BookmarkNode, BookmarkTree};

use super::super::favorites::{can_edit_favorites, request_favorite_icon};
use super::{BarCtx, Dialog, Fields, close, expanded_for, input, listen, save, set_dialog};
use crate::pages::bookmarks::edits;

pub fn open_editor(
    ctx: &BarCtx,
    bookmark: Option<BookmarkId>,
    folder: bool,
    parent: Option<BookmarkId>,
    index: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    edit(ctx, bookmark, folder, (parent, index), false, window, cx);
}

pub(crate) fn open_favorite(
    ctx: &BarCtx,
    id: Option<BookmarkId>,
    window: &mut Window,
    cx: &mut App,
) {
    if can_edit_favorites(ctx) {
        edit(ctx, id, false, (None, Some(0)), true, window, cx);
    }
}

fn edit(
    ctx: &BarCtx,
    bookmark: Option<BookmarkId>,
    folder: bool,
    (parent, index): (Option<BookmarkId>, Option<usize>),
    favorite: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let tree = ctx.tree();
    let node = bookmark
        .as_ref()
        .and_then(|id| tree.as_deref().and_then(|t| t.get(id.as_str())).cloned());
    if bookmark.is_some() && node.is_none() {
        return;
    }
    let (title, address) = match &node {
        Some(BookmarkNode::Url { title, url, .. }) => (title.clone(), url.clone()),
        Some(BookmarkNode::Folder { title, .. }) => (title.clone(), String::new()),
        None => (String::new(), String::new()),
    };
    let folder_kind = node
        .as_ref()
        .map_or(folder, |n| matches!(n, BookmarkNode::Folder { .. }));
    let chosen = node
        .as_ref()
        .and_then(BookmarkNode::parent)
        .cloned()
        .or(parent)
        .or_else(|| tree.as_deref().map(BookmarkTree::bar));
    let name = input("", &title, ctx, cx);
    let url = input("https://", &address, ctx, cx);
    let subscriptions = vec![
        listen(ctx, &name, save, close, cx),
        listen(ctx, &url, save, close, cx),
    ];
    let dialog = Dialog::Editor {
        bookmark: node.as_ref().map(|n| n.id().clone()),
        folder_kind,
        index,
        picker: !favorite && (!folder_kind || node.is_none()),
        favorite: favorite.then(|| ctx.profile.clone()),
        fields: Fields {
            expanded: expanded_for(tree.as_deref(), chosen.as_ref()),
            name: name.clone(),
            url,
            folder: chosen,
            take_focus: false,
            _subscriptions: subscriptions,
        },
    };
    set_dialog(ctx, dialog, &name, window, cx);
}

pub(crate) fn favorite_url(typed: &str) -> Option<String> {
    let url = yukon_state::omnibox::url::fixup_url(typed)?;
    yukon_state::omnibox::url::site_origin(&url)?;
    let (_, address) = url.split_once("://")?;
    let authority = address.split(['/', '?', '#']).next()?;
    (!authority.contains('@')).then_some(url)
}

pub(super) fn save_favorite(ctx: &BarCtx, id: Option<&BookmarkId>, title: &str, url: &str) -> bool {
    if !can_edit_favorites(ctx) {
        return false;
    }
    let store = ctx.host.store();
    let profile = &ctx.profile;
    let saved = if let Some(id) = id {
        let Some(tree) = ctx.tree() else { return false };
        let Some(BookmarkNode::Url {
            parent_id,
            url: previous,
            ..
        }) = tree.get(id.as_str())
        else {
            return false;
        };
        if parent_id != &tree.bar() {
            return false;
        }
        if url == previous {
            return edits::rename(store, profile, id, title);
        }
        edits::update(store, profile, id, title, Some(url))
    } else if let Some(tree) = ctx.tree() {
        edits::add_url(store, profile, &tree.bar(), Some(0), title, url).is_some()
    } else {
        edits::add_url_to_bar(store, profile, title, url).is_some()
    };
    if saved {
        request_favorite_icon(ctx.host.as_ref(), profile, url);
    }
    saved
}
