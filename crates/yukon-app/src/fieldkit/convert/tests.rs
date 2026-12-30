use std::sync::Arc;

use super::*;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::windows::WindowKind;
use yukon_state::{Action, BrowserStore, IdGen};

fn app_with(mut row: Download) -> (Arc<AppCoordinator>, Origin) {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("convert"),
    );
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            frame: None,
            url: None,
        })
        .unwrap()
        .window
        .unwrap();
    let mut state = (*store.snapshot()).clone();
    let tab = state.active_tab(window.as_str()).unwrap();
    let origin = Origin {
        window,
        profile: tab.profile_id.clone(),
        tab: tab.id.clone(),
    };
    row.profile = Some(state.engine_profile(&origin.profile));
    Arc::make_mut(&mut state.downloads).upsert(row);
    let app = AppCoordinator::new(
        Arc::new(BrowserStore::in_memory(
            state,
            IdGen::with_launch("test-convert"),
        )),
        Arc::new(yukon_engine::MockBrowserEngine::started()),
        crate::CoordinatorConfig::default(),
    );
    (app, origin)
}

#[test]
fn only_finished_regular_safe_downloads_in_the_selected_profile_are_offered() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (_dir, row) = io_tests::sample();
    let (app, origin) = app_with(row);
    let state = app.shown_state();
    let base = state.downloads.items().first().unwrap();
    for flags in 0..64 {
        let mut row = base.clone();
        if flags & 1 != 0 {
            row.state = DownloadState::Downloading;
        }
        if flags & 2 != 0 {
            row.off_the_record = Some(true);
        }
        if flags & 4 != 0 {
            row.dangerous = Some(true);
        }
        if flags & 8 != 0 {
            row.profile = Some("unrelated".to_owned());
        }
        if flags & 16 != 0 {
            row.mime_type = "application/x-executable".to_owned();
        }
        if flags & 32 != 0 {
            row.staging = Some("unverified".to_owned());
        }
        assert_eq!(eligible(&state, &origin.window, &row).is_some(), flags == 0);
    }
    let mut other = origin.clone();
    other.profile = ProfileId::new("other");
    assert!(handle(&app, &other, app.fieldkit.generation(), "").is_err());
    let panel = handle(&app, &origin, app.fieldkit.generation(), "").unwrap();
    let labels: Vec<_> = panel.rows[0]
        .buttons
        .iter()
        .map(|b| b.label.as_str())
        .collect();
    assert_eq!(labels, ["JPEG", "WebP", "PDF"]);
}

#[test]
fn panel_tokens_bind_the_picked_file_and_cannot_take_a_path_or_a_stale_request() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (dir, row) = io_tests::sample();
    let path = row.path.clone();
    let (app, origin) = app_with(row);
    let generation = app.fieldkit.generation();
    let get = |action| handle(&app, &origin, generation, action);
    let panel = get("").unwrap();
    let action = &panel.rows[0].buttons[0].action;
    assert!(!action.contains(&path));
    for action in [
        "jpg",
        "jpg::",
        "jpg:bogus:test:1",
        "jpg:bogus:../../test:1",
        "page:-1",
        &path,
    ] {
        assert!(get(action).is_err());
    }
    assert!(handle(&app, &origin, generation + 1, action).is_err());
    let busy = app.fieldkit.convert.lock();
    assert_eq!(get(action).unwrap_err().kind(), ErrorKind::WouldBlock);
    drop(busy);
    let result = get(action).unwrap();
    assert_eq!(result.rows[0].title, "Фото.jpg");
    assert_eq!(
        image::image_dimensions(dir.path().join("Фото.jpg")).unwrap(),
        (15, 11)
    );
    let bytes = std::fs::read(&path).unwrap();
    std::fs::rename(&path, dir.path().join("moved.png")).unwrap();
    std::fs::write(&path, bytes).unwrap();
    assert!(get(action).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
}
