use std::time::{Duration, Instant};

use futures::channel::oneshot;
use futures::future::{Either, select};

use super::*;

const RECHECK: i64 = 15 * 60 * 1000;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
pub(in crate::fieldkit) struct Timer {
    alarm: Option<Alarm>,
    queued: bool,
}

struct Alarm {
    when: i64,
    expected: Instant,
    _cancel: oneshot::Sender<()>,
}

impl Alarm {
    fn current(&self, when: i64, expected: Instant) -> bool {
        self.when == when
            && self
                .expected
                .max(expected)
                .duration_since(self.expected.min(expected))
                < Duration::from_secs(2)
    }
}

fn earliest(state: &BrowserState, after: i64) -> Option<i64> {
    let doc = state.persisted.extra.get(KEY)?;
    let entries = doc.get("entries")?.as_array()?;
    if doc.get("version")?.as_u64()? != 1 || entries.len() > MAX_TABS {
        return None;
    }
    entries
        .iter()
        .filter_map(|row| row.get("wake")?.get("at")?.as_i64())
        .filter(|at| *at > after && Timestamp::from_millisecond(*at).is_ok())
        .min()
}

fn restore_due(state: &BrowserState, now: i64, ids: &IdGen) -> Option<BrowserState> {
    let shelf = Shelf::load(state)?;
    let mut next = state.clone();
    let mut restored = 0;
    for item in &shelf.entries {
        if !item
            .wake
            .as_ref()
            .is_some_and(|wake| wake.at <= now && Timestamp::from_millisecond(wake.at).is_ok())
        {
            continue;
        }
        let Some(window) = destination(&next, item, None) else {
            continue;
        };
        let profile = &item.closed.tab.profile_id;
        if let Some(result) = restore_entry(
            &next,
            &window,
            profile,
            item.closed.id.as_str(),
            ids,
            now,
            true,
        ) {
            next = result;
            restored += 1;
            if restored == MAX_SELECTION {
                break;
            }
        }
    }
    (restored > 0).then_some(next)
}

fn arm(app: &AppCoordinator, when: Option<i64>, now: i64) {
    let Some(when) = when else {
        app.fieldkit.snooze.lock().alarm = None;
        return;
    };
    let Some(executor) = app.background_executor.get().cloned() else {
        return;
    };
    let remaining = Duration::from_millis(when.saturating_sub(now).max(0) as u64);
    let delay = remaining.min(DAY);
    let instant = Instant::now();
    let expected = instant.checked_add(remaining).unwrap_or(instant + delay);
    let cancel = {
        let mut timer = app.fieldkit.snooze.lock();
        if timer
            .alarm
            .as_ref()
            .is_some_and(|alarm| alarm.current(when, expected))
        {
            return;
        }
        let (sender, receiver) = oneshot::channel();
        timer.alarm = Some(Alarm {
            when,
            expected,
            _cancel: sender,
        });
        receiver
    };
    let weak = app.weak();
    app.spawn_uncounted(async move {
        if let Either::Right(_) = select(cancel, Box::pin(executor.timer(delay))).await
            && let Some(app) = weak.upgrade()
        {
            app.fieldkit.snooze.lock().alarm = None;
            start(&app);
        }
    });
}

fn check(app: &AppCoordinator) {
    let now = now_ms();
    let can_open = !app.pages_end_with_the_app() && !app.curtain_active() && !app.holds_windows();
    let due = earliest(&app.store.snapshot(), i64::MIN).is_some_and(|at| at <= now);
    let changed = due
        && can_open
        && app
            .store
            .edit(|state| {
                let next = restore_due(state, now, app.store.ids())?;
                Some((next, ()))
            })
            .is_some();
    if changed {
        app.store.flush_soon();
        app.mark_dirty();
    }
    let state = app.store.snapshot();
    let mut next = earliest(&state, i64::MIN);
    if !changed && next.is_some_and(|at| at <= now) {
        let retry = now.saturating_add(RECHECK);
        next = Some(earliest(&state, now).map_or(retry, |at| at.min(retry)));
    }
    app.fieldkit.snooze.lock().queued = false;
    arm(app, next, now);
}

pub(in crate::fieldkit) fn start(app: &AppCoordinator) {
    if app.pages_end_with_the_app() || app.background_executor.get().is_none() {
        return;
    }
    let state = app.store.snapshot();
    let Some(at) = earliest(&state, i64::MIN) else {
        app.fieldkit.snooze.lock().alarm = None;
        return;
    };
    let now = now_ms();
    if app.on_main_thread() && at > now {
        arm(app, Some(at), now);
        return;
    }
    let mut timer = app.fieldkit.snooze.lock();
    if !timer.queued {
        timer.queued = true;
        drop(timer);
        app.post_uncounted(check);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control_scope::ControlScope;
    use crate::tab_lifecycle::tests::World;

    #[test]
    fn wake_after_sleep_restores_due_tabs_once_without_stealing_focus() {
        let _scope = ControlScope::isolated();
        let world = World::new(3);
        let ids = world.app.store.ids();
        let mut state = world.app.store.snapshot().as_ref().clone();
        let front = &state.tabs[&world.front];
        let window = front.window_id.clone();
        let profile = front.profile_id.clone();
        for (i, id) in world.hidden.iter().enumerate() {
            let when = [20, 200, 30][i];
            state = parked_until(
                &state,
                &state.tabs[id],
                ids,
                10,
                Some(Wake {
                    at: when,
                    batch: ids.next("snooze"),
                }),
            )
            .unwrap();
        }
        let disk = super::super::tests::restart(&state);
        let base_len = disk.view_tabs(window.as_str(), Some(&profile)).len();
        assert_eq!(earliest(&disk, i64::MIN), Some(20));
        assert!(restore_due(&disk, 19, ids).is_none());
        let next = restore_due(&disk, 100, ids).unwrap();
        assert_eq!(earliest(&next, i64::MIN), Some(200));
        assert_eq!(next.active_tab(window.as_str()).unwrap().id, world.front);
        assert_eq!(
            next.view_tabs(window.as_str(), Some(&profile)).len(),
            base_len + 2
        );
        assert!(restore_due(&next, 100, ids).is_none());
        let done = restore_due(&next, 200, ids).unwrap();
        assert_eq!(earliest(&done, i64::MIN), None);
        assert_eq!(
            done.view_tabs(window.as_str(), Some(&profile)).len(),
            base_len + 3
        );
        assert_eq!(done.active_tab(window.as_str()).unwrap().id, world.front);
        assert!(restore_due(&done, 500, ids).is_none());
    }

    #[gpui::test]
    fn wake_observation_supersedes_one_pending_timer_and_processes_a_due_batch_once(
        cx: &mut gpui::TestAppContext,
    ) {
        let _threads = crate::test_fixtures::AppThreads::may_wake_windows(cx);
        let _scope = ControlScope::isolated();
        let world = World::new(1);
        let app = &world.app;
        assert!(app.background_executor.set(cx.executor()).is_ok());
        let before = app.store.snapshot().tabs.len();
        let later = now_ms() + 3_600_000;
        app.store
            .edit(|state| {
                let tab = &state.tabs[&world.hidden[0]];
                let wake = Wake {
                    at: later,
                    batch: "live".into(),
                };
                Some((
                    parked_until(state, tab, app.store.ids(), 1, Some(wake))?,
                    (),
                ))
            })
            .unwrap();
        start(app);
        start(app);
        assert_eq!(
            app.fieldkit.snooze.lock().alarm.as_ref().unwrap().when,
            later
        );
        app.store
            .edit(|state| {
                let mut shelf = Shelf::load(state)?;
                shelf.entries[0].wake.as_mut()?.at = 1;
                let mut next = state.clone();
                shelf.save(&mut next)?;
                Some((next, ()))
            })
            .unwrap();
        start(app);
        start(app);
        world.pump();
        assert!(!app.store.snapshot().persisted.extra.contains_key(KEY));
        assert!(app.fieldkit.snooze.lock().alarm.is_none());
        cx.executor().advance_clock(Duration::from_secs(7200));
        cx.run_until_parked();
        app.poll_parked();
        world.pump();
        let shown = app.store.snapshot();
        assert_eq!(shown.tabs.len(), before);
        assert_eq!(
            shown
                .tabs
                .values()
                .filter(|tab| tab.url == "https://hidden-0.example/")
                .count(),
            1
        );
    }

    #[test]
    fn rescheduling_replaces_obsolete_deadlines_and_detects_wall_clock_jumps() {
        let (sender, mut cancelled) = oneshot::channel();
        let now = Instant::now();
        let alarm = Alarm {
            when: 100,
            expected: now,
            _cancel: sender,
        };
        assert!(alarm.current(100, now));
        assert!(!alarm.current(90, now));
        assert!(!alarm.current(100, now + Duration::from_secs(60)));
        drop(alarm);
        assert!(cancelled.try_recv().is_err());
    }
}
