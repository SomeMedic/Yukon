use std::sync::Arc;

use super::*;
use yukon_engine::DownloadItem;
use yukon_state::actions::Action;

fn fixture() -> (tempfile::TempDir, Download) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, b"local test data").unwrap();
    let download = serde_json::from_value(serde_json::json!({
        "id": "notes",
        "path": path,
        "filename": "notes.txt",
        "mimeType": "text/plain",
        "state": "finished",
        "startTime": 1.0,
    }))
    .unwrap();
    (dir, download)
}

fn focused_app(download: &mut Download) -> (Arc<AppCoordinator>, WindowId) {
    let (app, _) = super::super::tests::downloads_app("download-guard");
    let window = app.focused_window().unwrap();
    app.dispatch_action(Action::FocusWindow {
        window: window.clone(),
    })
    .unwrap();
    let state = app.store().snapshot();
    download.profile =
        Some(state.engine_profile(&state.window(window.as_str()).unwrap().profile_id));
    (app, window)
}

#[test]
fn every_unfinished_or_engine_blocked_file_is_refused_even_with_a_local_name() {
    let (_dir, mut row) = fixture();
    for state in [
        DownloadState::Downloading,
        DownloadState::Failed,
        DownloadState::Cancelled,
        DownloadState::Finished,
    ] {
        for dangerous in [None, Some(true), Some(false)] {
            for mime in ["text/plain", "application/x-msdownload"] {
                row.state = state;
                row.dangerous = dangerous;
                row.mime_type = mime.into();
                let verdict = inspect(&row);
                if state != DownloadState::Finished || dangerous == Some(true) {
                    assert_eq!(verdict, Decision::Deny);
                } else if mime == "text/plain" {
                    assert!(matches!(verdict, Decision::Open(_)));
                } else {
                    assert!(matches!(verdict, Decision::Confirm(_)));
                }
            }
        }
    }
}

#[test]
fn one_approval_only_covers_the_same_download_in_the_same_window() {
    let (_dir, mut row) = fixture();
    let (app, window) = focused_app(&mut row);
    row.mime_type = "application/x-executable".into();
    let Decision::Confirm(file) = inspect(&row) else {
        panic!("review required")
    };
    let request = Request {
        download: row.clone(),
        window,
        file,
    };
    let mut state = (*app.store().snapshot()).clone();
    assert!(!request.still_applies(&state, inspect(&row)));
    for flags in 0..64 {
        let mut current = row.clone();
        if flags & 1 != 0 {
            current.start_time = Some(2.0);
        }
        if flags & 2 != 0 {
            current.profile = Some("other".into());
        }
        if flags & 4 != 0 {
            current.off_the_record = Some(true);
        }
        if flags & 8 != 0 {
            current.state = DownloadState::Cancelled;
        }
        if flags & 16 != 0 {
            current.filename = "changed.txt".into();
        }
        if flags & 32 != 0 {
            current.dangerous = Some(true);
        }
        Arc::make_mut(&mut state.downloads).upsert(current);
        assert_eq!(request.still_applies(&state, inspect(&row)), flags == 0);
    }
    Arc::make_mut(&mut state.downloads).upsert(row.clone());
    assert!(request.still_applies(&state, inspect(&row)));
    std::fs::write(&row.path, b"changed").unwrap();
    assert!(!request.still_applies(&state, inspect(&row)));
    row.file = Some(file);
    std::fs::rename(&row.path, Path::new(&row.path).with_extension("old")).unwrap();
    std::fs::write(&row.path, b"local test data").unwrap();
    assert_eq!(inspect(&row), Decision::Deny);
    Arc::make_mut(&mut state.windows).clear();
    assert!(!request.still_applies(&state, inspect(&row)));
}

#[gpui::test]
fn completion_and_control_cannot_approve_a_risky_download(cx: &mut gpui::TestAppContext) {
    let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
    let (_dir, mut row) = fixture();
    let (app, _) = focused_app(&mut row);
    assert!(app.background_executor.set(cx.executor()).is_ok());
    row.mime_type = "application/x-executable".into();
    app.hold_confirmations();
    app.toggle_opening_when_done(row.id.to_string());
    let mut item = DownloadItem {
        id: row.id.to_string(),
        filename: row.filename.clone(),
        path: row.path.clone(),
        state: "downloading".into(),
        mime_type: "text/plain".into(),
        ..DownloadItem::default()
    };
    app.engine_download_changed(row.profile.clone(), item.clone());
    assert!(app.opening_when_done(row.id.as_str()));
    assert_eq!(app.held_confirmations(), 0);
    item.state = "finished".into();
    item.mime_type.clone_from(&row.mime_type);
    app.engine_download_changed(row.profile.clone(), item);
    assert!(!app.opening_when_done(row.id.as_str()));
    assert_eq!(app.held_confirmations(), 0);
    cx.run_until_parked();
    app.poll_parked();
    assert_eq!(app.held_confirmations(), 1);
    let controlled = app.open_download_from_control(&row);
    cx.run_until_parked();
    assert_eq!(futures::FutureExt::now_or_never(controlled), Some(None));
    assert_eq!(app.held_confirmations(), 1);
    app.answer_held_confirmations(false);
    app.poll_parked();
    app.hold_confirmations();
    let mut manual = app.open_download_file(&row.path);
    assert_eq!(app.held_confirmations(), 0);
    cx.run_until_parked();
    app.poll_parked();
    assert_eq!(app.held_confirmations(), 1);
    app.answer_held_confirmations(false);
    app.poll_parked();
    assert_eq!(manual.try_recv().unwrap(), Some(false));
    assert_eq!(std::fs::read(row.path).unwrap(), b"local test data");
}

#[test]
fn open_warning_names_only_the_safe_basename_and_marks_the_action_destructive() {
    let path = Path::new("private-parent").join("report\u{202e}fdp\n.app");
    let warning = question(path.to_str().unwrap());
    assert!(warning.destructive);
    assert_eq!(warning.title, t("Open a potentially unsafe file?"));
    assert_eq!(warning.confirm, t("Open Anyway"));
    assert!(warning.message.contains("report�fdp�.app"));
    assert!(!warning.message.contains("private-parent"));
}

#[gpui::test]
fn approval_after_the_file_disappears_is_declined(cx: &mut gpui::TestAppContext) {
    let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
    let (_dir, mut row) = fixture();
    let (app, _) = focused_app(&mut row);
    assert!(app.background_executor.set(cx.executor()).is_ok());
    app.engine_download_changed(
        row.profile.clone(),
        DownloadItem {
            id: row.id.to_string(),
            filename: row.filename.clone(),
            path: row.path.clone(),
            state: "finished".into(),
            mime_type: "application/x-executable".into(),
            ..DownloadItem::default()
        },
    );
    app.hold_confirmations();
    let mut reply = app.open_download_file(&row.path);
    cx.run_until_parked();
    app.poll_parked();
    assert_eq!(app.held_confirmations(), 1);
    assert_eq!(reply.try_recv().unwrap(), None);
    std::fs::remove_file(&row.path).unwrap();
    app.answer_held_confirmations(true);
    app.poll_parked();
    cx.run_until_parked();
    app.poll_parked();
    assert_eq!(reply.try_recv().unwrap(), Some(false));
    assert_eq!(app.held_confirmations(), 0);
}
