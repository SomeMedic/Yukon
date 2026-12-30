use super::*;
use crate::control_scope::ControlScope;
use futures::executor::block_on;
use serde_json::json;
use std::path::Path;
use yukon_engine::MockBrowserEngine;
use yukon_state::actions::NewTabSource;
use yukon_state::model::Orientation;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserStore, IdGen, NewTab, ProfileId, TabId, WindowId};
use yukon_ui::fieldkit::LockScope;

const A: &str = "https://maps.example/parks";
const B: &str = "https://notes.example/field";
const DRAFT: &str = "https://draft.example/";

fn fixture() -> (Arc<BrowserStore>, Origin) {
    let store = Arc::new(BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("pairs"),
    ));
    let window = open(&store, DRAFT);
    let origin = origin(&store, &window);
    (store, origin)
}

fn origin(store: &BrowserStore, window: &WindowId) -> Origin {
    let state = store.snapshot();
    let tab = state.active_tab(window.as_str()).unwrap();
    Origin {
        window: window.clone(),
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    }
}

fn open(store: &BrowserStore, url: &str) -> WindowId {
    store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            frame: None,
            url: Some(url.into()),
        })
        .unwrap()
        .window
        .unwrap()
}

fn add(store: &BrowserStore, window: &WindowId, url: &str) -> TabId {
    store
        .dispatch(Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                background: true,
                ..Default::default()
            },
        })
        .unwrap()
        .tab
        .unwrap()
}

fn split(store: &BrowserStore, a: &TabId, b: &TabId) -> yukon_state::SplitId {
    let id = store
        .dispatch(Action::SplitTabs {
            tabs: vec![a.clone(), b.clone()],
            orientation: Orientation::Vertical,
        })
        .unwrap()
        .split
        .unwrap();
    store
        .dispatch(Action::ResizeSplit {
            split: id.clone(),
            sizes: vec![0.35, 0.65],
        })
        .unwrap();
    id
}

fn item() -> Pair {
    Pair {
        name: "Atlas".into(),
        pages: [A, B].map(|url| pair::Page {
            url: url.into(),
            container: None,
        }),
        sizes: [0.35, 0.65],
        orientation: Orientation::Vertical,
    }
}

fn app(store: Arc<BrowserStore>, root: &Path) -> Arc<AppCoordinator> {
    AppCoordinator::new(
        store,
        Arc::new(MockBrowserEngine::started()),
        crate::CoordinatorConfig {
            data_dir: Some(root.into()),
            ..Default::default()
        },
    )
}

fn submit(app: &AppCoordinator, origin: &Origin, action: &str, input: &str) -> Panel {
    block_on(run(
        app,
        &Request {
            navigation: app.store().snapshot().tabs[&origin.tab].page.nav_seq,
            origin: origin.clone(),
            generation: app.fieldkit.generation(),
            tool: Tool::Pairs,
            action: action.to_owned(),
            input: input.to_owned(),
        },
    ))
}

fn button(panel: &Panel, prefix: &str) -> String {
    panel
        .rows
        .iter()
        .flat_map(|row| row.buttons.iter())
        .find(|b| b.action.starts_with(prefix))
        .unwrap()
        .action
        .clone()
}

#[test]
fn a_pair_saved_in_the_panel_reopens_after_restart_and_can_be_edited_and_deleted() {
    let _scope = ControlScope::isolated();
    let dir = tempfile::tempdir().unwrap();
    let (source, from) = fixture();
    let first = add(&source, &from.window, A);
    let second = add(&source, &from.window, B);
    split(&source, &first, &second);
    let initial = app(source, dir.path());
    let list = submit(&initial, &from, "", "");
    let panel = submit(&initial, &from, &button(&list, "capture:"), "");
    let prompt = panel.prompt.unwrap();
    assert!(prompt.value.contains("maps.example"));
    let saved = submit(&initial, &from, &prompt.submit, "  Архив  ");
    assert!(saved.rows.iter().any(|r| r.title == "Архив"));
    drop(initial);
    let (store, from) = fixture();
    let target = app(store.clone(), dir.path());
    let list = submit(&target, &from, "", "");
    let edit = submit(&target, &from, &button(&list, "edit:"), "");
    let rename = edit.prompt.unwrap().submit;
    let list = submit(&target, &from, &rename, "Field work");
    assert!(list.rows.iter().any(|r| r.title == "Field work"));
    let edit = submit(&target, &from, &button(&list, "edit:"), "");
    let stale = button(&list, "open:");
    let list = submit(&target, &from, &button(&edit, "swap:"), "");
    assert!(!submit(&target, &from, &stale, "").dismiss);
    let revision = store.current().0;
    assert!(submit(&target, &from, &button(&list, "open:"), "").dismiss);
    assert_eq!(store.current().0, revision + 1);
    let view = store.snapshot();
    assert_eq!(view.tabs[&from.tab].url, DRAFT);
    let active = origin(&store, &from.window);
    let split = view.split_of(active.tab.as_str()).unwrap();
    assert_eq!(split.orientation, Orientation::Vertical);
    assert_eq!([split.slots[0].size(), split.slots[1].size()], [0.65, 0.35]);
    assert_eq!(view.tabs[&active.tab].url, B);
    let list = submit(&target, &active, "", "");
    let edit = submit(&target, &active, &button(&list, "edit:"), "");
    let remove = submit(&target, &active, &button(&edit, "remove:"), "");
    let list = submit(&target, &active, &button(&remove, "delete:"), "");
    assert!(!list.rows.iter().any(|r| r.title == "Field work"));
    assert!(Arc::ptr_eq(&view, &store.snapshot()));
}

#[test]
fn restores_create_only_missing_pages_and_preserve_drafts_and_existing_split_identity() {
    for existing in 0..4 {
        let (store, from) = fixture();
        let pages = [A, B].map(|url| {
            let bit = if url == A { 1 } else { 2 };
            (existing & bit != 0).then(|| add(&store, &from.window, url))
        });
        let pair = item();
        let before = store.snapshot();
        let plan = Plan::choose(&before, &from, &pair).unwrap();
        plan.restore_in_store(&store, &from, &pair, |_| true)
            .unwrap();
        let after = store.snapshot();
        assert_eq!(
            after.tabs.len(),
            before.tabs.len() + pages.iter().filter(|tab| tab.is_none()).count()
        );
        assert_eq!(
            after.tabs[&from.tab].page.nav_seq,
            before.tabs[&from.tab].page.nav_seq
        );
        assert_eq!(after.tabs[&from.tab].url, DRAFT);
        let first = origin(&store, &from.window);
        let split = after.split_of(first.tab.as_str()).unwrap();
        let ids = split.tab_ids();
        for (i, saved) in pages.iter().enumerate() {
            if let Some(id) = saved {
                assert_eq!(id, &ids[i])
            }
        }
        assert_eq!(after.tabs[&ids[0]].url, A);
        assert_eq!(after.tabs[&ids[1]].url, B);
        let sid = split.id.clone();
        store
            .dispatch_batch(vec![
                Action::ReverseSplit { split: sid.clone() },
                Action::FlipSplit { split: sid.clone() },
                Action::ResizeSplit {
                    split: sid.clone(),
                    sizes: vec![0.8, 0.2],
                },
            ])
            .unwrap();
        let chooser = origin(&store, &from.window);
        Plan::choose(&store.snapshot(), &chooser, &pair)
            .unwrap()
            .restore_in_store(&store, &chooser, &pair, |_| true)
            .unwrap();
        let reopened = store.snapshot();
        assert_eq!(reopened.tabs.len(), after.tabs.len());
        assert_eq!(reopened.splits[&sid].orientation, Orientation::Vertical);
        assert_eq!(reopened.splits[&sid].tab_ids(), ids);
        assert_eq!(reopened.splits[&sid].slots[0].size(), 0.35);
    }
}

#[test]
fn conflicts_never_dissolve_another_split_or_move_tabs_between_windows() {
    let (store, from) = fixture();
    let first = add(&store, &from.window, A);
    let another = open(&store, B);
    let before = store.snapshot();
    assert!(Plan::choose(&before, &from, &item()).is_none());
    let third = add(&store, &from.window, "https://third.example/");
    split(&store, &first, &third);
    let copy = add(&store, &from.window, B);
    let before = store.snapshot();
    assert!(Plan::choose(&before, &from, &item()).is_none());
    assert!(before.split_of(copy.as_str()).is_none());
    let last = add(&store, &another, A);
    let id = split(&store, &last, &origin(&store, &another).tab);
    let plan = Plan::choose(&store.snapshot(), &from, &item()).unwrap();
    assert_eq!(plan.window, another);
    let before = store.snapshot();
    plan.restore_in_store(&store, &from, &item(), |_| true)
        .unwrap();
    let after = store.snapshot();
    assert_eq!(before.tabs.len(), after.tabs.len());
    assert_eq!(after.split_of(last.as_str()).unwrap().id, id);
    assert_eq!(
        before.windows[&from.window].tab_ids,
        after.windows[&from.window].tab_ids
    );
}

#[test]
fn a_navigated_pane_invalidates_both_the_prompt_and_the_pending_restore() {
    let _scope = ControlScope::isolated();
    let dir = tempfile::tempdir().unwrap();
    let (store, from) = fixture();
    let a = add(&store, &from.window, A);
    let b = add(&store, &from.window, B);
    split(&store, &a, &b);
    let app = app(store.clone(), dir.path());
    let list = submit(&app, &from, "", "");
    let form = submit(&app, &from, &button(&list, "capture:"), "");
    let plan = Plan::choose(&store.snapshot(), &from, &item()).unwrap();
    store
        .dispatch(Action::Navigate {
            tab: b,
            input: "https://other.example/".into(),
        })
        .unwrap();
    let state = store.snapshot();
    assert!(
        plan.restore_in_store(&store, &from, &item(), |_| true)
            .is_err()
    );
    let saved = submit(&app, &from, &form.prompt.unwrap().submit, "Stale");
    assert!(saved.rows.iter().all(|r| r.title != "Stale"));
    assert!(!dir.path().join("Pairs").exists());
    assert!(Arc::ptr_eq(&state, &store.snapshot()));
}

#[test]
fn the_archive_rejects_foreign_or_invalid_data_and_deduplicates_reversed_entries() {
    let (store, from) = fixture();
    let root = tempfile::tempdir().unwrap();
    let key = owner(&store.snapshot(), &from.profile).unwrap();
    let other = store
        .dispatch(Action::CreateProfile {
            name: "Other".into(),
            color: None,
            icon: None,
        })
        .unwrap()
        .profile
        .unwrap();
    let other = owner(&store.snapshot(), &other).unwrap();
    let mut book = Library::read(root.path(), &key).unwrap();
    assert!(book.save(item()));
    let mut reverse = item();
    reverse.pages.reverse();
    assert!(book.save(reverse));
    assert_eq!(book.entries.len(), 1);
    book.write(root.path()).unwrap();
    assert!(
        Library::read(root.path(), &other)
            .unwrap()
            .entries
            .is_empty()
    );
    assert!(Library::read(root.path(), "../x").is_err());
    assert!(
        owner(
            &store.snapshot(),
            &ProfileId::incognito(&from.window, &from.profile)
        )
        .is_none()
    );
    let file = root.path().join("Pairs").join(format!("{key}.json"));
    for (path, value) in [
        ("/owner", json!(other)),
        ("/version", json!(0)),
        ("/entries/0/name", json!("  ")),
        ("/entries/0/pages/0/url", json!("javascript:alert(1)")),
        (
            "/entries/0/pages/0/url",
            json!("https://id.example/?token=sensitive"),
        ),
        (
            "/entries/0/pages/0/url",
            json!("https://user:pass@id.example/"),
        ),
        ("/entries/0/pages/0/url", json!("yukon://settings")),
        (
            "/entries/0/pages/0/url",
            json!("https://id.example/#secret"),
        ),
        ("/entries/0/sizes", json!([0.0, 1.0])),
        ("/entries/0/sizes", json!([0.8, 0.8])),
        ("/entries/0/pages/0/container", json!("")),
    ] {
        let mut raw = serde_json::to_value(&book).unwrap();
        *raw.pointer_mut(path).unwrap() = value;
        std::fs::write(&file, raw.to_string()).unwrap();
        assert!(Library::read(root.path(), &key).is_err(), "{path}");
    }
}

#[test]
fn ghost_and_private_tabs_never_become_pair_sources_or_restore_targets() {
    let (store, from) = fixture();
    let ghost = store
        .dispatch(Action::NewTab {
            window: from.window.clone(),
            tab: NewTab {
                url: Some(A.into()),
                source: NewTabSource::Ghost,
                background: true,
                ..Default::default()
            },
        })
        .unwrap()
        .tab
        .unwrap();
    let hidden = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: None,
            frame: None,
            url: Some(B.into()),
        })
        .unwrap()
        .window
        .unwrap();
    let state = store.snapshot();
    let private = origin(&store, &hidden);
    assert!(!pair::usable(&state, &state.tabs[&ghost], &from.profile));
    assert!(!current(&state, &private));
    assert!(Plan::choose(&state, &private, &item()).is_none());
    Plan::choose(&state, &from, &item())
        .unwrap()
        .restore_in_store(&store, &from, &item(), |_| true)
        .unwrap();
    let after = store.snapshot();
    assert_eq!(after.tabs.len(), state.tabs.len() + 2);
    assert!(after.split_of(ghost.as_str()).is_none());
    assert!(after.split_of(private.tab.as_str()).is_none());
}

#[test]
fn locked_sources_and_saved_addresses_are_hidden_and_stale_open_commands_cannot_bypass_locks() {
    let _scope = ControlScope::isolated();
    let world = crate::tab_lifecycle::tests::World::new(2);
    let app = &world.app;
    let before = app.store().snapshot();
    let window = &before.tabs[&world.front].window_id;
    let source = origin(app.store(), window);
    split(app.store(), &world.front, &world.hidden[0]);
    let key = owner(&before, &source.profile).unwrap();
    let salt = RandomState::new();
    let pair = pair::candidates(&app.store().snapshot(), &source, &salt, &key)
        .pop()
        .unwrap()
        .1;
    let dir = tempfile::tempdir().unwrap();
    let mut book = Library::read(dir.path(), &key).unwrap();
    assert!(book.save(pair.clone()));
    let list = panel::list(&app.store().snapshot(), &source, &book, &salt, None);
    let stale = button(&list, "open:");
    assert!(app.seed_private_lock(window, LockScope::Tab));
    app.store()
        .dispatch(Action::ActivateTab {
            tab: world.hidden[1].clone(),
        })
        .unwrap();
    let next = origin(app.store(), window);
    let state = app.store().snapshot();
    assert!(current(&state, &next));
    assert!(pair::candidates(&state, &next, &salt, &key).is_empty());
    assert!(Plan::choose(&state, &next, &pair).is_none());
    let list = panel::list(&state, &next, &book, &salt, None);
    assert!(!format!("{list:?}").contains("front.example"));
    let command = Request {
        navigation: state.tabs[&next.tab].page.nav_seq,
        origin: next,
        tool: Tool::Pairs,
        action: stale,
        generation: 0,
        input: String::new(),
    };
    assert!(panel::handle(&state, &command, &mut book, &salt).is_err());
}
