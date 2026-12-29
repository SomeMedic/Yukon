use super::{Panel, safe_url, unavailable};
use crate::coordinator::AppCoordinator;
use std::collections::HashSet;
use yukon_state::bookmarks::BookmarkNode;
use yukon_state::{Action, ActionError, BookmarkId, BrowserStore, ProfileId};
use yukon_ui::i18n::{t, tf};

pub(super) fn write(
    store: &BrowserStore,
    profile: &ProfileId,
    folder: Option<BookmarkId>,
    title: &str,
    pages: &[(String, String)],
) -> Result<(BookmarkId, usize), ActionError> {
    let mut destination = None;
    let mut added = 0;
    store.dispatch_batch_with(|tx| {
        let browser = store.snapshot();
        if profile.is_incognito() || !browser.profiles.contains_key(profile) || pages.is_empty() {
            return Err(ActionError::Invalid("missing branch or profile"));
        }
        let existing = browser.bookmarks_of(profile);
        let parent =
            match folder.filter(|id| existing.is_some_and(|tree| tree.is_folder(id.as_str()))) {
                Some(id) => id,
                None => tx
                    .run_batch_action(Action::AddBookmarkFolder {
                        profile: profile.clone(),
                        parent: None,
                        title: title.to_owned(),
                        index: None,
                    })?
                    .bookmark
                    .clone()
                    .ok_or(ActionError::Invalid("missing bookmark folder"))?,
            };
        let mut seen = HashSet::new();
        if let Some(tree) = existing {
            for child in tree.children(parent.as_str()) {
                if let Some(BookmarkNode::Url { url, .. }) = tree.get(child.as_str())
                    && let Ok(url) = url::Url::parse(url)
                {
                    seen.insert(url);
                }
            }
        }
        for (url, label) in pages {
            if !safe_url(url) {
                return Err(ActionError::Invalid("unsafe branch address"));
            }
            let canonical =
                url::Url::parse(url).map_err(|_| ActionError::Invalid("invalid branch address"))?;
            if !seen.insert(canonical) {
                continue;
            }
            tx.run_batch_action(Action::AddBookmarkAt {
                profile: profile.clone(),
                parent: Some(parent.clone()),
                index: None,
                title: label.clone(),
                url: url.clone(),
            })?;
            added += 1;
        }
        destination = Some(parent);
        Ok(())
    })?;
    Ok((
        destination.ok_or(ActionError::Invalid("missing branch folder"))?,
        added,
    ))
}

pub(super) fn save(app: &AppCoordinator, profile: &ProfileId, id: u64) -> Panel {
    let (folder, title, links) = {
        let mut state = app.fieldkit.branch.lock();
        let Some(branch) = state.branch(profile, id) else {
            return unavailable();
        };
        let title = tf("Branch · {name}", &[("name", &branch.title)]);
        (branch.folder.clone(), title, branch.links.clone())
    };
    let Ok((folder, added)) = write(app.store(), profile, folder, &title, &links) else {
        return Panel::new(t(
            "Could not save the collection. Branch tabs are still open.",
        ));
    };
    app.mark_dirty();
    let browser = app.shown_state();
    let name = browser
        .bookmarks_of(profile)
        .and_then(|tree| tree.get(folder.as_str()))
        .map_or(title.as_str(), BookmarkNode::title);
    let mut state = app.fieldkit.branch.lock();
    let Some(branch) = state.branch(profile, id) else {
        return unavailable();
    };
    branch.folder = Some(folder);
    let mut panel = branch.review(&browser, id);
    panel.message = tf(
        "Bookmarks added to “{name}”: {count}. Existing links were skipped.",
        &[("name", name), ("count", &added.to_string())],
    );
    panel
}
