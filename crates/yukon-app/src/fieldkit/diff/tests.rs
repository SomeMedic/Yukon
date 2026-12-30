use std::sync::Arc;

use futures::executor::block_on;
use yukon_engine::CaptureFrame;
use yukon_state::actions::PageUpdate;
use yukon_state::tabs::SecurityState;
use yukon_state::{Action, NewTab};

use super::*;

fn fixture() -> (Arc<AppCoordinator>, Origin, TabId) {
    let (app, _) = crate::coordinator::tests::plain_app();
    let state = app.shown_state();
    let window = state.focus_order[0].clone();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
    let new_tab = |url: Option<&str>| {
        let tab = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: url.map(str::to_string),
                    ..NewTab::default()
                },
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        tab
    };
    let page = new_tab(Some("https://diff.test/page?keyname=private-value"));
    let tab = new_tab(None);
    app.dispatch_action(Action::UpdatePage {
        tab: page.clone(),
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    (
        app,
        Origin {
            window,
            profile,
            tab,
        },
        page,
    )
}

fn panel(app: &AppCoordinator, origin: &Origin, action: &str) -> Panel {
    block_on(run(
        app,
        &origin.window,
        &origin.profile,
        Tool::Diff,
        action,
        "",
    ))
}

fn frame(width: u32, color: u8) -> (TabId, String, CaptureFrame) {
    let mut bgra = [0, 0, 0, 255].repeat(width as usize);
    bgra[0] = color;
    (
        TabId::new("source"),
        "diff.test".into(),
        CaptureFrame {
            frame: 1,
            width,
            height: 1,
            points_width: f64::from(width),
            points_height: 1.0,
            bgra,
        },
    )
}

fn baseline(revision: u64) -> Record {
    Record {
        revision,
        before: Sample {
            tab: TabId::new("source"),
            host: "diff.test".into(),
            image: Image::from_frame(2, 1, vec![0, 0, 0, 255, 0, 0, 0, 255]).unwrap(),
        },
        comparison: None,
    }
}

#[test]
fn the_comparison_is_local_and_can_be_recalculated_promoted_and_reset() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, _) = fixture();
    let before = block_on(process(&app, 1, None, Some(frame(2, 0)))).unwrap();
    let smaller = block_on(process(&app, 2, Some(before.clone()), Some(frame(1, 200))));
    assert_eq!(smaller.err(), Some(Error::Size(2, 1)));
    let saved = block_on(process(&app, 2, Some(before), Some(frame(2, 4)))).unwrap();
    {
        let mut state = app.fieldkit.diff.lock();
        state.serial = 2;
        state.save(&origin.profile, saved);
    }
    let initial = panel(&app, &origin, "");
    assert_eq!(initial.previews.len(), 3);
    assert!(
        initial.rows[0]
            .detail
            .contains(&pixels::DISPLAY.to_string())
    );
    assert!(initial.previews[2].detail.contains("0 / 2"));
    let exact = panel(&app, &origin, "threshold/2");
    assert!(exact.previews[2].detail.contains("1 / 2"));
    let stale = panel(&app, &origin, "reset/2");
    assert_eq!(stale.previews.len(), 3);
    let promoted = panel(&app, &origin, "promote/3");
    assert_eq!(promoted.previews.len(), 1);
    assert!(Arc::ptr_eq(
        &promoted.previews[0].bgra,
        &exact.previews[1].bgra
    ));
    let empty = panel(&app, &origin, "reset/4");
    assert!(empty.previews.is_empty());
    assert!(app.fieldkit.diff.lock().records.is_empty());
}

#[test]
fn resume_is_scoped_to_the_origin_and_acknowledged_once() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, _) = fixture();
    app.fieldkit.diff.lock().pending = Some(Return {
        origin: origin.clone(),
        id: 8,
        error: Some(Error::Failed),
    });
    let other = Origin {
        tab: TabId::new("different"),
        ..origin.clone()
    };
    assert_eq!(resume(&app, &other), 0);
    assert_eq!(resume(&app, &origin), 8);
    let failed = panel(&app, &origin, "");
    assert_eq!(resume(&app, &origin), 0);
    assert_ne!(panel(&app, &origin, "").message, failed.message);
}

#[test]
fn clearing_a_profile_forgets_pixels_pending_work_and_return_tokens() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, _) = fixture();
    let mut state = app.fieldkit.diff.lock();
    let other = ProfileId::new("other");
    state.save(&origin.profile, baseline(1));
    state.save(&other, baseline(2));
    state.busy = Some((origin.profile.clone(), 3));
    state.pending = Some(Return {
        origin: origin.clone(),
        id: 1,
        error: None,
    });
    clear(&mut state, |profile| profile == &origin.profile);
    assert!(state.pending.is_none());
    assert!(state.busy.is_none());
    assert!(!state.records.contains_key(&origin.profile));
    assert!(state.records.contains_key(&other));
    for n in 3..=10 {
        state.save(&ProfileId::new(format!("profile{n}")), baseline(n));
    }
    assert_eq!(state.records.len(), PROFILES);
    assert!(state.records.values().all(|record| record.revision >= 7));
}

#[test]
fn the_picker_rejects_sensitive_or_stale_pages_and_never_renders_the_query() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    let browser = app.shown_state();
    let mut tab = browser.tab(page.as_str()).unwrap().as_ref().clone();
    let initial = panel(&app, &origin, "");
    assert!(!format!("{initial:?}").contains("private-value"));
    tab.live.security = SecurityState::Dangerous;
    assert!(capture::target(&app, &browser, &origin, &tab).is_none());
    let mut tab = browser.tab(page.as_str()).unwrap().as_ref().clone();
    tab.url = "https://diff.test/login?token=hidden".into();
    assert!(capture::target(&app, &browser, &origin, &tab).is_none());
    if !crate::capture::captures_frames("https://diff.test/") {
        assert!(initial.rows.is_empty());
        return;
    }
    let button = &initial.rows[0].buttons[0].action;
    app.dispatch_action(Action::UpdatePage {
        tab: page,
        update: PageUpdate {
            loading: Some(true),
            ..Default::default()
        },
    })
    .unwrap();
    let stale = panel(&app, &origin, button);
    assert!(stale.previews.is_empty());
    assert!(!stale.message.is_empty());
    assert!(valid(&app.shown_state(), &origin));
}

#[gpui::test]
fn the_tab_switch_is_guarded_on_the_way_out_and_back(cx: &mut gpui::TestAppContext) {
    if !crate::capture::captures_frames("https://diff.test/") {
        return;
    }
    let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    assert!(app.background_executor.set(cx.executor()).is_ok());
    let browser = app.shown_state();
    let source = browser.tab(page.as_str()).unwrap();
    let key = capture::target(&app, &browser, &origin, source).unwrap();
    assert!(capture::Flight::start(&app, &origin, key.wrapping_add(1)).is_none());
    let first = capture::Flight::start(&app, &origin, key).unwrap();
    assert!(first.current(&app));
    assert!(first.restore(&app));
    assert!(valid(&app.shown_state(), &origin));
    let next = capture::Flight::start(&app, &origin, key).unwrap();
    let other = app
        .dispatch_action(Action::NewTab {
            window: origin.window.clone(),
            tab: NewTab::default(),
        })
        .unwrap()
        .tab
        .unwrap();
    assert!(!next.current(&app));
    assert!(!next.restore(&app));
    assert_eq!(
        app.shown_state()
            .active_tab(origin.window.as_str())
            .unwrap()
            .id,
        other
    );
}

#[gpui::test]
fn presentation_timeout_restores_the_original_tab_and_keeps_the_baseline(
    cx: &mut gpui::TestAppContext,
) {
    use futures::FutureExt;
    if !crate::capture::captures_frames("https://diff.test/") {
        return;
    }
    let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
    let _scope = crate::control_scope::ControlScope::isolated();
    let (app, origin, page) = fixture();
    assert!(app.background_executor.set(cx.executor()).is_ok());
    {
        let mut state = app.fieldkit.diff.lock();
        state.serial = 1;
        state.save(&origin.profile, baseline(1));
    }
    let listed = panel(&app, &origin, "");
    let action = &listed.rows[1].buttons[0].action;
    let mut request = std::pin::pin!(run(
        &app,
        &origin.window,
        &origin.profile,
        Tool::Diff,
        action,
        ""
    ));
    assert!(request.as_mut().now_or_never().is_none());
    assert_eq!(
        app.shown_state()
            .active_tab(origin.window.as_str())
            .unwrap()
            .id,
        page
    );
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let failed = request.as_mut().now_or_never().unwrap();
    assert!(valid(&app.shown_state(), &origin));
    assert_ne!(resume(&app, &origin), 0);
    let restored = panel(&app, &origin, "");
    assert_eq!(resume(&app, &origin), 0);
    assert_eq!(restored.message, failed.message);
    assert_eq!(restored.previews.len(), 1);
    assert!(Arc::ptr_eq(
        &restored.previews[0].bgra,
        &listed.previews[0].bgra
    ));
    assert!(app.fieldkit.diff.lock().busy.is_none());
}
