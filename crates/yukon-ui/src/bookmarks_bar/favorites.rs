use gpui::{AnyWindowHandle, App, Pixels, Window};
use yukon_state::bookmarks::{BookmarkNode, BookmarkTree};
use yukon_state::{BookmarkId, ProfileId};

use super::{BarCtx, context_menu, dialog, native};
use crate::host::{NativeMenuItem, UiHost};
use crate::pages::bookmarks::edits;

pub(super) fn can_edit_favorites(ctx: &BarCtx) -> bool {
    let state = ctx.host.store().snapshot();
    state.settings.show_bookmarks
        && state.window(ctx.window.as_str()).is_some_and(|window| {
            !window.profile_id.is_incognito() && window.profile_id == ctx.profile
        })
}

pub(crate) fn favorite_icon_url(url: &str) -> Option<String> {
    let origin = yukon_state::omnibox::url::site_origin(url)?;
    Some(format!("{origin}/favicon.ico"))
}

pub(crate) fn request_favorite_icon(host: &dyn UiHost, profile: &ProfileId, url: &str) {
    if !profile.is_incognito()
        && let Some(icon) = favorite_icon_url(url)
        && host.page_favicon(profile, url).is_none()
    {
        let _ = host.favicon_image(profile, &icon);
    }
}

pub(crate) fn open_favorite_menu(
    ctx: &BarCtx,
    id: BookmarkId,
    at: gpui::Point<Pixels>,
    window_handle: AnyWindowHandle,
    cx: &mut App,
) {
    let mut items = native::open_link_items(ctx.split);
    items.push(NativeMenuItem::separator());
    items.extend(native::copy_link_items(1));
    items.extend([
        NativeMenuItem::separator(),
        NativeMenuItem::new("editFavorite", "Edit Bookmark…", "pencil"),
        NativeMenuItem::new("addFavorite", "Add Bookmark", "plus"),
        NativeMenuItem::separator(),
        NativeMenuItem::new("deleteFavorite", "Remove Bookmark", "trash"),
    ]);
    // AppKit receives menu titles verbatim. These entries are commands only,
    // so the bookmark's own title is never passed through translation.
    if ctx.host.native_menus() {
        localize_commands(&mut items);
    }
    context_menu::show(ctx, Some(id), items, at, window_handle, cx);
}

fn localize_commands(items: &mut [NativeMenuItem]) {
    for item in items {
        item.title = crate::i18n::tr(&item.title).to_owned();
        localize_commands(&mut item.children);
    }
}

pub(super) fn handle_choice(
    ctx: &BarCtx,
    tree: &BookmarkTree,
    found: Option<&BookmarkNode>,
    choice: &str,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if matches!(choice, "editFavorite" | "addFavorite" | "deleteFavorite") {
        let Some(BookmarkNode::Url { id, parent_id, .. }) = found else {
            return true;
        };
        if *parent_id != tree.bar() || !can_edit_favorites(ctx) {
            return true;
        }
        match choice {
            "deleteFavorite" => {
                edits::remove_many(ctx.host.store(), &ctx.profile, std::slice::from_ref(id));
            }
            _ => dialog::open_favorite(
                ctx,
                (choice == "editFavorite").then(|| id.clone()),
                window,
                cx,
            ),
        }
        return true;
    }
    false
}
