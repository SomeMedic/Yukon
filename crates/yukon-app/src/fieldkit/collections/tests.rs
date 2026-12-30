use super::pages::{Entry, Pick};
use super::*;
use crate::control_scope::ControlScope;
use crate::coordinator::ShellEffect;
use crate::tab_lifecycle::tests::World;
use futures::executor::block_on;
use yukon_state::tabs::SecurityState;
use yukon_state::{Action, NewTab, PageUpdate};
use yukon_ui::fieldkit::{LockScope, Tool};

const PAGE: &str = "https://a.example/one?lang=ru";
const OTHER: &str = "https://b.example/two";

fn request(app: &AppCoordinator, tab: &TabId) -> Request {
    let state = app.shown_state();
    let tab = &state.tabs[tab];
    Request {
        navigation: tab.page.nav_seq,
        origin: Origin {
            window: tab.window_id.clone(),
            profile: tab.profile_id.clone(),
            tab: tab.id.clone(),
        },
        tool: Tool::Collections,
        action: String::new(),
        generation: app.fieldkit.generation(),
        input: String::new(),
    }
}

fn action(panel: &Panel, verb: &str) -> String {
    panel
        .rows
        .iter()
        .flat_map(|row| &row.buttons)
        .find(|button| button.action.starts_with(&format!("{verb}:")))
        .unwrap_or_else(|| panic!("missing {verb} in {panel:?}"))
        .action
        .clone()
}

fn copies(app: &AppCoordinator) -> Vec<String> {
    app.take_effects()
        .into_iter()
        .filter_map(|effect| match effect {
            ShellEffect::Copy(text) => Some(text),
            _ => None,
        })
        .collect()
}

fn page(url: &str) -> Entry {
    Entry::Page {
        url: url.into(),
        title: "Guide".into(),
    }
}

#[test]
fn persisted_collections_validate_profile_addresses_revisions_and_capacity() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let key = digest("a");
    let mut library = Library::read(root, key.clone()).unwrap();
    let revision = Uuid::new_v4();
    library.collections.push(Collection {
        revision,
        name: "Озёра".into(),
        items: vec![page(PAGE)],
    });
    library.write(root).unwrap();
    assert!(
        Library::read(root, digest("b"))
            .unwrap()
            .collections
            .is_empty()
    );
    assert!(Library::read(root, "../a".into()).is_err());
    let file = root.join("Collections").join(format!("{key}.json"));
    let bytes = std::fs::read(&file).unwrap();
    for invalid in [
        PAGE,
        "file:///local",
        "javascript:void(0)",
        "https://u:pw@example.org/",
        "https://a.example/?token=private",
        "https://a.example/#access_token=secret",
        "https://a.example/a\nb",
        "https://EXAMPLE.org",
    ] {
        library.collections[0].items.push(page(invalid));
        assert!(library.write(root).is_err(), "{invalid}");
        library.collections[0].items.pop();
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
    library.collections.push(Collection {
        revision,
        name: "Another".into(),
        items: vec![page(OTHER)],
    });
    assert!(library.write(root).is_err());
    let item = page(PAGE);
    assert!(archive::fits(std::iter::repeat_n(&item, 256)));
    assert!(!archive::fits(std::iter::repeat_n(&item, 257)));
    let restored = Library::read(root, key).unwrap();
    assert_eq!(restored.collections.len(), 1);
    assert_eq!(restored.collections[0].name, "Озёра");
    assert_eq!(restored.collections[0].items, [page(PAGE)]);
    let other = digest("wrong owner");
    std::fs::write(
        root.join("Collections").join(format!("{other}.json")),
        &bytes,
    )
    .unwrap();
    assert!(Library::read(root, other).is_err());
}

#[test]
fn preview_escapes_titles_and_note_markup_and_keeps_plain_export_links_only() {
    let entries = [
        Entry::Page {
            title: "A](bad) <script>".into(),
            url: "https://a.example/a(b)#part".into(),
        },
        Entry::Note {
            site: "https://a.example".into(),
            text: "Сводка\n[open](bad)".into(),
        },
        page(OTHER),
    ]
    .map(|item| Pick { item, source: None });
    assert_eq!(
        panel::render(&entries, Format::Links).unwrap(),
        format!("https://a.example/a(b)#part\n{OTHER}")
    );
    assert_eq!(
        panel::render(&entries, Format::Markdown).unwrap(),
        "- [A\\](bad) \\<script\\>](<https://a.example/a(b)#part>)\n- [Guide](<https://b.example/two>)\n\n> Сводка\n> \\[open\\](bad)"
    );
    assert!(panel::render(&entries[1..2], Format::Links).is_none());
}

#[test]
fn only_safe_selected_tabs_in_this_profile_are_admitted() {
    let _scope = ControlScope::isolated();
    let world = World::new(1);
    let app = &world.app;
    let id = &world.hidden[0];
    let request = request(app, &world.front);
    let initial = app.shown_state();
    for mask in 0..128 {
        let mut state = (*initial).clone();
        let tab = Arc::make_mut(Arc::make_mut(&mut state.tabs).get_mut(id).unwrap());
        tab.url = PAGE.to_owned();
        if mask & 1 != 0 {
            tab.profile_id = ProfileId::new("other")
        }
        if mask & 2 != 0 {
            tab.window_id = WindowId::new("other")
        }
        if mask & 4 != 0 {
            tab.live.peek = true
        }
        if mask & 8 != 0 {
            tab.live.ghost_url = Some(OTHER.into())
        }
        if mask & 16 != 0 {
            tab.live.security = SecurityState::Dangerous
        }
        if mask & 32 != 0 {
            tab.live.navigation = Some(OTHER.into())
        }
        if mask & 64 != 0 {
            tab.profile_id = ProfileId::incognito(&tab.window_id, &tab.profile_id)
        }
        let window = Arc::make_mut(
            Arc::make_mut(&mut state.windows)
                .get_mut(&request.origin.window)
                .unwrap(),
        );
        window.chrome.selection = vec![id.clone()];
        let choices = Choices::gather(&state, &request.origin, Vec::new()).unwrap();
        assert_eq!(
            choices.selected.len(),
            usize::from(mask == 0),
            "case {mask}"
        );
    }
}

#[test]
fn tab_and_workspace_locks_hide_live_and_saved_sources() {
    let _scope = ControlScope::isolated();
    for scope in [LockScope::Tab, LockScope::Workspace] {
        let world = World::new(1);
        let app = &world.app;
        let window = app.shown_state().tabs[&world.front].window_id.clone();
        let before = request(app, &world.front);
        let initial = Choices::gather(&app.store().snapshot(), &before.origin, Vec::new()).unwrap();
        assert_eq!(initial.selected.len(), 1);
        assert!(app.seed_private_lock(&window, scope));
        assert!(Choices::gather(&app.store().snapshot(), &before.origin, Vec::new()).is_none());
        app.dispatch_action(Action::ActivateTab {
            tab: world.hidden[0].clone(),
        })
        .unwrap();
        let other = request(app, &world.hidden[0]);
        let choices = Choices::gather(&app.store().snapshot(), &other.origin, Vec::new());
        if scope == LockScope::Workspace {
            assert!(choices.is_none());
            continue;
        }
        let choices = choices.unwrap();
        let mut pick = initial.selected[0].clone();
        assert!(!choices.current(&pick));
        pick.source = None;
        assert!(!choices.current(&pick));
        assert!(!choices.current(&Pick {
            item: Entry::Note {
                site: pick.item.site(),
                text: "Private".into()
            },
            source: None
        }));
    }
}

struct Fixture {
    _root: tempfile::TempDir,
    app: Arc<AppCoordinator>,
    window: WindowId,
    front: TabId,
    first: TabId,
}

impl Fixture {
    fn open() -> Self {
        let root = tempfile::tempdir().unwrap();
        let (app, _mock) = crate::coordinator::tests::unstarted_app_with(
            "collections",
            crate::CoordinatorConfig {
                data_dir: Some(root.path().to_owned()),
                ..Default::default()
            },
        );
        app.start();
        app.pump();
        let window = app.shown_state().focus_order[0].clone();
        let open = |url: Option<&str>| {
            let id = app
                .dispatch_action(Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: url.map(str::to_owned),
                        ..NewTab::default()
                    },
                })
                .unwrap()
                .tab
                .unwrap();
            app.reconcile();
            id
        };
        let first = open(Some(PAGE));
        let duplicate = open(Some("https://A.example:443/one?lang=ru"));
        let second = open(Some(OTHER));
        let front = open(None);
        app.dispatch_action(Action::SelectTabs {
            window: window.clone(),
            tabs: vec![first.clone(), duplicate, second],
        })
        .unwrap();
        Self {
            _root: root,
            app,
            window,
            front,
            first,
        }
    }

    fn send(&self, action: &str, input: &str) -> Panel {
        let mut req = request(&self.app, &self.front);
        req.action = action.to_owned();
        req.input = input.to_owned();
        block_on(run(&self.app, &req))
    }
}

#[test]
fn copies_only_the_last_preview_once_and_rejects_replayed_or_changed_sources() {
    let _scope = ControlScope::isolated();
    let fixture = Fixture::open();
    let app = &fixture.app;
    let initial = fixture.send("", "");
    assert_eq!(
        initial.rows.iter().filter(|row| row.detail == PAGE).count(),
        1
    );
    let links = action(&initial, "links");
    fixture.send(&links.replace("links:", "copy:"), "ignored");
    assert!(copies(app).is_empty());
    let initial = fixture.send("", "");
    let preview = fixture.send(&action(&initial, "links"), "Name");
    let shown = &preview.rows[0].detail;
    assert_eq!(shown.lines().count(), 2);
    assert!(shown.contains(PAGE));
    assert!(shown.contains(OTHER));
    assert!(copies(app).is_empty());
    let copy = action(&preview, "copy");
    let next = fixture.send(&copy, "replace the clipboard contents");
    assert_eq!(copies(app).as_slice(), std::slice::from_ref(shown));
    assert_eq!(next.prompt.as_ref().unwrap().value, "Name");
    fixture.send(&copy, "");
    assert!(copies(app).is_empty());
    let preview = fixture.send(&action(&next, "markdown"), "");
    assert!(preview.rows[0].detail.contains(&format!("(<{PAGE}>)")));
    app.dispatch_action(Action::UpdatePage {
        tab: fixture.first.clone(),
        update: PageUpdate {
            url: Some("https://c.example/changed".into()),
            ..Default::default()
        },
    })
    .unwrap();
    let stale = fixture.send(&action(&preview, "copy"), "");
    assert!(copies(app).is_empty());
    assert_eq!(stale.message, changed());
}

#[test]
fn selected_notes_require_markdown_and_saved_copies_survive_source_edits_and_reopening() {
    let _scope = ControlScope::isolated();
    let fixture = Fixture::open();
    let app = &fixture.app;
    let profile = request(app, &fixture.front).origin.profile;
    let note = |action: &str, input: &str| {
        block_on(notes::run(
            app,
            &fixture.window,
            &profile,
            Tool::Notes,
            action,
            input,
        ))
    };
    let sources = note("", "");
    let add = sources.rows.last().unwrap().buttons[0].action.clone();
    let save = note(&add, "").editor.unwrap().save;
    let saved = note(&save, "Проверить карту");
    let edit = saved
        .rows
        .iter()
        .find(|row| row.title == "Проверить карту")
        .unwrap()
        .buttons[0]
        .action
        .clone();
    let initial = fixture.send("", "");
    let selected = fixture.send(&action(&initial, "add"), "");
    let plain = fixture.send(&action(&selected, "links"), "Trip");
    assert!(!plain.rows[0].detail.contains("Проверить карту"));
    let selected = fixture.send(&action(&plain, "edit"), "");
    let saved = fixture.send(&selected.prompt.as_ref().unwrap().submit, "Trip");
    assert!(saved.rows.iter().any(|row| row.title == "Trip"));
    let update = note(&edit, "").editor.unwrap().save;
    note(&update, "Изменено");
    clear(&mut app.fieldkit.collections.lock(), |_| true);
    let reopened = fixture.send("", "");
    let loaded = fixture.send(&action(&reopened, "open"), "");
    let preview = fixture.send(&action(&loaded, "markdown"), "Trip");
    let text = &preview.rows[0].detail;
    assert!(text.contains("> Проверить карту"));
    assert!(!text.contains("Изменено"));
    assert!(copies(app).is_empty());
    let copied = fixture.send(&action(&preview, "copy"), "");
    assert_eq!(copies(app).as_slice(), std::slice::from_ref(text));
    let renamed = fixture.send(&copied.prompt.as_ref().unwrap().submit, "Renamed");
    assert!(renamed.rows.iter().any(|row| row.title == "Renamed"));
    assert!(!renamed.rows.iter().any(|row| row.title == "Trip"));
    let mut list = renamed;
    for confirm in [false, true] {
        let mut req = request(app, &fixture.front);
        req.action = action(&list, "delete");
        req.input = "Renamed".to_owned();
        app.hold_confirmations();
        list = block_on(async {
            let response = run(app, &req);
            futures::pin_mut!(response);
            assert!(futures::poll!(&mut response).is_pending());
            assert_eq!(app.held_confirmations(), 1);
            app.answer_held_confirmations(confirm);
            response.await
        });
        assert_eq!(list.rows.iter().any(|row| row.title == "Renamed"), !confirm);
    }
    assert!(note("", "").rows.iter().any(|row| row.title == "Изменено"));
    assert!(app.shown_state().tabs.contains_key(&fixture.first));
}

#[test]
fn locking_a_source_after_preview_prevents_copy_and_hides_its_saved_collection() {
    let _scope = ControlScope::isolated();
    let fixture = Fixture::open();
    let app = &fixture.app;
    let initial = fixture.send("", "");
    let saved = fixture.send(
        &initial.prompt.as_ref().unwrap().submit,
        "Private itinerary",
    );
    let preview = fixture.send(&action(&saved, "links"), "Private itinerary");
    let copy = action(&preview, "copy");
    app.store()
        .dispatch(Action::ActivateTab {
            tab: fixture.first.clone(),
        })
        .unwrap();
    assert!(app.seed_private_lock(&fixture.window, LockScope::Tab));
    app.store()
        .dispatch(Action::ActivateTab {
            tab: fixture.front.clone(),
        })
        .unwrap();
    let denied = fixture.send(&copy, "");
    assert!(copies(app).is_empty());
    let current = fixture.send("", "");
    for panel in [denied, current] {
        let displayed = format!("{panel:?}");
        assert!(!displayed.contains(PAGE));
        assert!(!displayed.contains("Private itinerary"));
    }
}

#[test]
fn profile_reuse_cannot_revive_a_preview_or_read_an_old_library() {
    let _scope = ControlScope::isolated();
    let world = World::new(0);
    let initial = world.app.shown_state();
    let profile = &initial.tabs[&world.front].profile_id;
    let mut next = (*initial).clone();
    Arc::make_mut(Arc::make_mut(&mut next.profiles).get_mut(profile).unwrap()).created_at += 1;
    let before = owner(&initial, profile).unwrap();
    let after = owner(&next, profile).unwrap();
    assert_ne!(before, after);
    let mut state = State::default();
    let a = state.slot(profile, &before);
    let b = state.slot(profile, &after);
    assert!(!Arc::ptr_eq(&a, &b));
    clear(&mut state, |id| id == profile);
    assert!(!Arc::ptr_eq(&b, &state.slot(profile, &after)));
}

#[cfg(unix)]
#[test]
fn refuses_a_collections_directory_linked_outside_the_profile_root() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let book = Library::read(root.path(), digest("owner")).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("Collections")).unwrap();
    assert!(Library::read(root.path(), digest("owner")).is_err());
    assert!(book.write(root.path()).is_err());
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn a_closed_or_held_window_cannot_supply_a_selection_or_authorize_copy() {
    let _scope = ControlScope::isolated();
    let fixture = Fixture::open();
    let app = &fixture.app;
    let request = request(app, &fixture.front);
    let initial = fixture.send("", "");
    let preview = fixture.send(&action(&initial, "links"), "Trip");
    let mut closed = (*app.shown_state()).clone();
    Arc::make_mut(&mut closed.window_order).retain(|id| id != &fixture.window);
    assert!(Choices::gather(&closed, &request.origin, Vec::new()).is_none());
    app.held_windows.lock().insert(fixture.window.clone());
    assert!(Choices::gather(&app.shown_state(), &request.origin, Vec::new()).is_none());
    let denied = fixture.send(&action(&preview, "copy"), "");
    assert!(copies(app).is_empty());
    assert!(!format!("{denied:?}").contains(PAGE));
    app.held_windows.lock().remove(&fixture.window);
}
