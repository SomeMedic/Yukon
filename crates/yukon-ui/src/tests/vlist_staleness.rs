use std::sync::Arc;

use gpui::{Modifiers, TestAppContext, point, px};
use yukon_state::downloads::{Download, DownloadState};
use yukon_state::settings::SettingsPatch;
use yukon_state::windows::Popover;
use yukon_state::{Action, DownloadId};

use super::support::settings_window;
use super::support::{Browser, InWindow, OpenWindow, active_profile as profile};
use crate::UiHost;
use crate::bind_global_keybindings;
use crate::mock::MockUiHost;
use crate::pages::bookmarks::edits;
use crate::pages::downloads::CARD_HEIGHT;
use crate::primitives::virtual_list;
use crate::settings::rows::Pane;

fn sample_download(id: &str, name: &str, state: DownloadState) -> Download {
    Download {
        id: DownloadId::new(id),
        url: format!("https://files.example/{name}"),
        path: format!("/nowhere/{name}"),
        filename: name.to_owned(),
        state,
        failure_reason: None,
        paused: false,
        dangerous: None,
        received: 10.0,
        total: 100.0,
        speed: 0.0,
        mime_type: "application/octet-stream".into(),
        profile: None,
        off_the_record: None,
        staging: None,
        start_time: None,
        file: None,
        tab: None,
        extra: Default::default(),
    }
}

#[gpui::test]
fn bookmarks_page_virtual_lists_skip_rebuilds_and_track_mutations(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let profile = profile(&browser);
    let store = browser.host.store();
    let alpha = edits::add_url_to_bar(store, &profile, "Alpha", "https://alpha.example/").unwrap();
    let beta = edits::add_url_to_bar(store, &profile, "Beta", "https://beta.example/").unwrap();
    let folder = edits::add_folder_to_bar(store, &profile, "Work").unwrap();
    let nested = edits::add_folder(store, &profile, &folder, None, "Nested").unwrap();

    let tab = browser.new_tab(cx, "yukon://bookmarks");
    browser.redraw(cx);

    let rows_key = format!("bookmarks-rows:{tab}");
    let tree_key = format!("bookmarks-tree:{tab}");
    let rows_builds = virtual_list::sync_builds(&rows_key);
    let tree_builds = virtual_list::sync_builds(&tree_key);
    assert_eq!(rows_builds, 1);
    assert_eq!(tree_builds, 1);
    assert_eq!(
        virtual_list::item_keys(&rows_key),
        vec![
            gpui::SharedString::from(alpha.as_str().to_owned()),
            gpui::SharedString::from(beta.as_str().to_owned()),
            gpui::SharedString::from(folder.as_str().to_owned()),
        ]
    );

    for _ in 0..3 {
        browser.redraw(cx);
    }
    assert_eq!(virtual_list::sync_builds(&rows_key), rows_builds);
    assert_eq!(virtual_list::sync_builds(&tree_key), tree_builds);

    let gamma = edits::add_url_to_bar(store, &profile, "Gamma", "https://gamma.example/").unwrap();
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&rows_key), rows_builds + 1);
    assert!(
        virtual_list::item_keys(&rows_key)
            .iter()
            .any(|k| k.as_ref() == gamma.as_str())
    );

    edits::remove_many(store, &profile, std::slice::from_ref(&beta));
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&rows_key), rows_builds + 2);
    assert!(
        !virtual_list::item_keys(&rows_key)
            .iter()
            .any(|k| k.as_ref() == beta.as_str())
    );

    let page = browser.drawn(cx, "bookmarks-page");
    let search_point = point(page.center().x, page.top() + px(26.));
    {
        let mut visual = browser.visual(cx);
        visual.simulate_click(search_point, Modifiers::none());
        visual.run_until_parked();
    }
    let before_filter = virtual_list::sync_builds(&rows_key);
    browser.typed(cx, "Gamma");
    browser.redraw(cx);
    assert!(virtual_list::sync_builds(&rows_key) > before_filter);
    assert_eq!(
        virtual_list::item_keys(&rows_key),
        vec![gpui::SharedString::from(gamma.as_str().to_owned())]
    );

    let sub = edits::add_folder(store, &profile, &nested, None, "Deep").unwrap();
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&tree_key), tree_builds + 3);
    assert!(
        !virtual_list::item_keys(&tree_key)
            .iter()
            .any(|k| k.as_ref() == sub.as_str())
    );
}

#[gpui::test]
fn downloads_page_and_popover_skip_rebuilds_and_track_lifecycle(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.upsert_download(
        cx,
        sample_download("d1", "first.zip", DownloadState::Downloading),
    );
    let tab = browser.new_tab(cx, "yukon://downloads");
    browser.redraw(cx);

    let page_key = format!("downloads-page:{}:{tab}", browser.window);
    let page_builds = virtual_list::sync_builds(&page_key);
    assert_eq!(page_builds, 1);
    assert_eq!(
        virtual_list::item_keys(&page_key),
        vec![gpui::SharedString::from("d1")]
    );
    let active_height = virtual_list::item_heights(&page_key)[0];
    assert!(active_height > CARD_HEIGHT);

    for _ in 0..3 {
        browser.redraw(cx);
    }
    assert_eq!(virtual_list::sync_builds(&page_key), page_builds);

    browser.upsert_download(
        cx,
        sample_download("d1", "first.zip", DownloadState::Finished),
    );
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&page_key), page_builds + 1);
    assert_eq!(virtual_list::item_heights(&page_key)[0], CARD_HEIGHT);

    browser.upsert_download(
        cx,
        sample_download("d2", "second.pdf", DownloadState::Finished),
    );
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&page_key), page_builds + 2);
    assert_eq!(virtual_list::item_keys(&page_key).len(), 2);

    browser.set_popover(cx, Some(Popover::Downloads));
    browser.redraw(cx);
    let pop_key = format!("downloads-popover:{}", browser.window);
    let pop_builds = virtual_list::sync_builds(&pop_key);
    assert_eq!(pop_builds, 1);
    assert_eq!(virtual_list::item_keys(&pop_key).len(), 2);

    for _ in 0..3 {
        browser.redraw(cx);
    }
    assert_eq!(virtual_list::sync_builds(&pop_key), pop_builds);

    browser.act(cx, Action::RemoveDownload { id: "d1".into() });
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&page_key), page_builds + 3);
    assert_eq!(virtual_list::sync_builds(&pop_key), pop_builds + 1);
    assert_eq!(
        virtual_list::item_keys(&pop_key),
        vec![gpui::SharedString::from("d2")]
    );
}

#[gpui::test]
fn bookmarks_bar_folder_menu_skips_rebuilds_and_tracks_folder_edits(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let profile = profile(&browser);
    let store = browser.host.store();
    let folder = edits::add_folder_to_bar(store, &profile, "Work").unwrap();
    let first = edits::add_url(
        store,
        &profile,
        &folder,
        None,
        "First",
        "https://first.example/",
    )
    .unwrap();
    browser.patch(cx, SettingsPatch::new().set("bookmarksBar", "always"));
    browser.click(cx, "bookmarks-bar-item:Work");
    assert!(browser.bounds(cx, "bookmark-folder-menu:0").is_some());

    let menu_key = format!("bookmark-folder:{}:0:{folder}", browser.window);
    let builds = virtual_list::sync_builds(&menu_key);
    assert_eq!(builds, 1);
    assert_eq!(
        virtual_list::item_keys(&menu_key),
        vec![gpui::SharedString::from(first.as_str().to_owned())]
    );

    for _ in 0..3 {
        browser.redraw(cx);
    }
    assert_eq!(virtual_list::sync_builds(&menu_key), builds);

    let second = edits::add_url(
        store,
        &profile,
        &folder,
        None,
        "Second",
        "https://second.example/",
    )
    .unwrap();
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&menu_key), builds + 1);
    assert_eq!(
        virtual_list::item_keys(&menu_key),
        vec![
            gpui::SharedString::from(first.as_str().to_owned()),
            gpui::SharedString::from(second.as_str().to_owned()),
        ]
    );

    edits::remove_many(store, &profile, &[first]);
    browser.redraw(cx);
    assert_eq!(virtual_list::sync_builds(&menu_key), builds + 2);
    assert_eq!(
        virtual_list::item_keys(&menu_key),
        vec![gpui::SharedString::from(second.as_str().to_owned())]
    );
}

#[gpui::test]
fn settings_virtual_lists_skip_rebuilds_and_invalidate_on_filter_changes(cx: &mut TestAppContext) {
    cx.update(bind_global_keybindings);
    let host = MockUiHost::fresh();
    let shared: Arc<dyn UiHost> = host;
    let handle = settings_window(cx, shared);
    cx.run_until_parked();

    handle.with_view(cx, |view, _, cx| {
        view.pane = Pane::Shortcuts;
        cx.notify();
    });
    cx.run_until_parked();

    let shortcuts_key = "settings:shortcuts";
    let builds = virtual_list::sync_builds(shortcuts_key);
    assert!(builds >= 1);
    let all_count = virtual_list::item_keys(shortcuts_key).len();
    assert!(all_count > 5);

    for _ in 0..3 {
        cx.in_window(handle.into(), |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    assert_eq!(virtual_list::sync_builds(shortcuts_key), builds);

    handle.with_view(cx, |view, _, cx| {
        view.shortcut_query = "downloads".into();
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(virtual_list::sync_builds(shortcuts_key), builds + 1);
    assert!(virtual_list::item_keys(shortcuts_key).len() < all_count);

    handle.with_view(cx, |view, _, cx| {
        view.query = "bookmarks".into();
        cx.notify();
    });
    cx.run_until_parked();

    let results_key = "settings:results";
    let res_builds = virtual_list::sync_builds(results_key);
    assert!(res_builds >= 1);
    let first_results = virtual_list::item_keys(results_key);
    assert!(!first_results.is_empty());

    for _ in 0..3 {
        cx.in_window(handle.into(), |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    assert_eq!(virtual_list::sync_builds(results_key), res_builds);

    handle.with_view(cx, |view, _, cx| {
        view.query = "downloads".into();
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(virtual_list::sync_builds(results_key), res_builds + 1);
    assert_ne!(virtual_list::item_keys(results_key), first_results);
}

#[gpui::test]
fn library_find_uses_the_visible_page_field_and_leaves_web_find_unchanged(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    for url in ["yukon://bookmarks", "yukon://history", "yukon://downloads"] {
        let tab = browser.new_tab(cx, url);
        browser.redraw(cx);
        browser.keys(cx, "cmd-f");
        let focused = browser
            .handle
            .update(cx, |_, window, cx| {
                crate::pages::library_search_focused(&browser.window, &tab, window, cx)
            })
            .unwrap();
        assert!(focused, "{url}");
        assert!(
            !browser.state().tab(tab.as_str()).unwrap().live.find.open,
            "{url}"
        );
    }
    let web = browser.new_tab(cx, "https://example.test/regular");
    browser.redraw(cx);
    browser.keys(cx, "cmd-f");
    assert!(browser.state().tab(web.as_str()).unwrap().live.find.open);
}

#[gpui::test]
fn themed_bookmarks_switch_between_saved_cards_and_folder_tree(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    let profile = profile(&browser);
    edits::add_url_to_bar(
        browser.host.store(),
        &profile,
        "Alpha",
        "https://alpha.example/",
    )
    .unwrap();
    browser.new_tab(cx, "yukon://bookmarks");
    browser.redraw(cx);
    let cover = browser.drawn(cx, "bookmark-cover-0");
    let search = browser.drawn(cx, "page-search");
    let organize = browser.drawn(cx, "bookmarks-organize");
    let create = browser.drawn(cx, "bookmarks-new-folder");
    assert_eq!(
        search.size.width,
        px(yukon_theme::layout::library::SEARCH_WIDTH)
    );
    assert!(organize.right() <= search.left());
    assert!(search.right() <= create.left());
    assert_eq!(
        cover.size.height,
        px(yukon_theme::layout::library::COVER_HEIGHT)
    );
    assert!(browser.bounds(cx, "bookmarks-tree").is_none());
    browser.click(cx, "bookmarks-list-mode");
    browser.redraw(cx);
    browser.drawn(cx, "bookmarks-tree");
    assert!(browser.bounds(cx, "bookmark-cover-0").is_none());
    browser.click(cx, "bookmarks-grid-mode");
    browser.redraw(cx);
    browser.drawn(cx, "bookmark-cover-0");
}

#[gpui::test]
fn themed_history_reflows_when_two_rows_are_selected_and_cleared(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    for name in ["one", "two", "three", "four"] {
        browser.act(
            cx,
            Action::RecordVisit {
                profile: profile(&browser),
                url: format!("https://{name}.example/"),
                title: name.to_owned(),
                favicon: None,
            },
        );
    }
    browser.new_tab(cx, "yukon://history");
    browser.redraw(cx);
    let before = browser.drawn(cx, "history-check-1");
    browser.click(cx, "history-check-1");
    browser.redraw(cx);
    browser.drawn(cx, "history-selection-bar");
    browser.click(cx, "history-check-3");
    browser.redraw(cx);
    browser.drawn(cx, "history-delete-selection");
    let selected = browser.drawn(cx, "history-check-1");
    assert_eq!(
        selected.origin.y - before.origin.y,
        px(yukon_theme::layout::library::HISTORY_BAR)
    );
    browser.click(cx, "history-cancel-selection");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "history-selection-bar").is_none());
    assert_eq!(
        browser.drawn(cx, "history-check-1").origin.y,
        before.origin.y
    );
}

#[gpui::test]
fn themed_downloads_lay_out_active_progress_and_move_finished_items(cx: &mut TestAppContext) {
    let browser = Browser::open_themed(cx);
    browser.upsert_download(
        cx,
        sample_download("a", "first.zip", DownloadState::Downloading),
    );
    browser.upsert_download(
        cx,
        sample_download("b", "second.pdf", DownloadState::Finished),
    );
    let tab = browser.new_tab(cx, "yukon://downloads");
    browser.redraw(cx);
    let key = format!("downloads-page:{}:{tab}", browser.window);
    let keys = virtual_list::item_keys(&key);
    assert_eq!(keys[0].as_ref(), "a");
    let toggle = browser.drawn(cx, "download-toggle:a");
    let cancel = browser.drawn(cx, "download-cancel:a");
    let more = browser.drawn(cx, "download-more-a");
    let progress = browser.drawn(cx, "download-progress-a");
    assert!(progress.right() <= more.left());
    assert!(more.right() <= toggle.left());
    assert!(toggle.right() <= cancel.left());
    assert_eq!(
        progress.size.height,
        px(yukon_theme::layout::library::PROGRESS)
    );
    browser.drawn(cx, "downloads-clear-all");
    let height = virtual_list::item_heights(&key).iter().sum::<f32>();
    browser.upsert_download(
        cx,
        sample_download("a", "first.zip", DownloadState::Finished),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "download-toggle:a").is_none());
    assert!(virtual_list::item_heights(&key).iter().sum::<f32>() < height);
}
