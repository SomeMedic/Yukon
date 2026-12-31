use super::*;

const PROFILE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);
const PROFILE_POLL: std::time::Duration = std::time::Duration::from_millis(40);

fn import_tick(wait: std::time::Duration) -> futures::channel::oneshot::Receiver<()> {
    crate::counted::sleep_under("import-wait", wait)
}

async fn import_profile_ready(
    me: &std::sync::Weak<AppCoordinator>,
    profile: &ProfileId,
    bookmarks: bool,
    cancel: &AtomicBool,
) -> bool {
    let deadline = std::time::Instant::now() + PROFILE_WAIT;
    loop {
        match me
            .upgrade()
            .map(|coordinator| coordinator.import_target_ready(profile, bookmarks))
        {
            None => return false,
            Some(Some(ready)) => return ready,
            Some(None) => {}
        }
        if cancel.load(Ordering::Acquire) || std::time::Instant::now() >= deadline {
            return false;
        }
        if import_tick(PROFILE_POLL).await.is_err() {
            return false;
        }
    }
}

fn count_finished_import(
    tallies: &std::collections::HashMap<&'static str, Tally>,
    listing: Option<&yukon_ui::host_data::ExtensionListing>,
) {
    yukon_telemetry::counts::count("import_runs");
    let failed_kinds = tallies
        .values()
        .filter(|tally| matches!(tally.state(), StageState::Failed(_)))
        .count();
    yukon_telemetry::counts::add("import_kinds_done", (tallies.len() - failed_kinds) as u64);
    yukon_telemetry::counts::add("import_kinds_failed", failed_kinds as u64);
    if let Some(listing) = listing {
        use yukon_ui::host_data::LeftOutReason;
        let listed: usize = listing.targets.iter().map(|t| t.extensions.len()).sum();
        yukon_telemetry::counts::add("import_extensions_listed", listed as u64);
        for left in &listing.left_out {
            yukon_telemetry::counts::count(match left.reason {
                LeftOutReason::Installed => "import_extensions_skipped_installed",
                LeftOutReason::ManifestV2 => "import_extensions_skipped_mv2",
                LeftOutReason::Unpacked => "import_extensions_skipped_unpacked",
                LeftOutReason::Policy => "import_extensions_skipped_policy",
                LeftOutReason::External => "import_extensions_skipped_external",
                LeftOutReason::NotWebStore => "import_extensions_skipped_not_web_store",
            });
        }
    }
}

fn link_tab_totals(
    tallies: &mut std::collections::HashMap<&'static str, Tally>,
    linked: &[&'static str],
) {
    for &kind in linked {
        if let Some((done, problems)) = tallies.get("tabs").map(|t| (t.done, t.problems.clone())) {
            let tally = tallies.entry(kind).or_default();
            tally.done = done;
            if tally.problems.is_empty() {
                tally.problems = problems;
            }
        }
    }
}

fn publish_ready(
    progress: &mut yukon_ui::host_data::ImportProgress,
    tallies: &std::collections::HashMap<&'static str, Tally>,
    pending: &std::collections::HashMap<&'static str, usize>,
) {
    if progress.finished {
        return;
    }
    for stage in &mut progress.stages {
        if pending.get(stage.key.as_str()).is_some_and(|n| *n > 0) {
            continue;
        }
        if let Some(tally) = tallies.get(stage.key.as_str()) {
            stage.done = tally.done;
            stage.total = Some(tally.done);
            stage.state = tally.state();
        } else if stage.state == StageState::Running {
            stage.state = StageState::Done;
        }
    }
}

impl AppCoordinator {
    fn installed_extension_ids(&self, profile: &ProfileId) -> HashSet<String> {
        self.bridge
            .lock()
            .extension_lists
            .get(profile)
            .map(|items| items.iter().map(|(item, _)| item.id.clone()).collect())
            .unwrap_or_default()
    }

    pub(super) fn complete_import_batch(
        &self,
        run: u64,
        cancel: &Arc<AtomicBool>,
        plan: &ImportPlan,
        batch: ImportBatch,
        adoption: EngineAdoption,
        consent: Option<yukon_telemetry::Consent>,
    ) {
        let ImportBatch {
            mut tallies,
            groups,
            later,
            addresses_landed,
            sessions,
        } = batch;
        let linked = ["spaces", "pinnedTabs"]
            .into_iter()
            .filter(|kind| wants(plan, kind))
            .collect::<Vec<_>>();
        if sessions.is_empty() {
            link_tab_totals(&mut tallies, &linked);
        }
        if cancel.load(Ordering::Acquire) {
            return;
        }
        let listing = extensions::plan_listing(&plan.source_name, &groups, |profile| {
            self.installed_extension_ids(profile)
        });
        if later.is_empty() {
            self.restore_sessions(run, sessions, &mut tallies, &linked);
            self.finish_import(run, cancel, tallies, listing, adoption, consent);
            return;
        }
        let mut pending = std::collections::HashMap::new();
        if !sessions.is_empty() {
            pending.insert("tabs", 1);
            pending.extend(linked.iter().map(|kind| (*kind, 1)));
        }
        for kind in later.iter().filter_map(|job| job.kind) {
            *pending.entry(kind).or_default() += 1;
        }
        self.update_import(run, |progress| publish_ready(progress, &tallies, &pending));
        let me = self.weak();
        let cancel = Arc::clone(cancel);
        self.spawn(async move {
            for job in later {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let ready = import_profile_ready(&me, &job.profile, job.bookmarks, &cancel).await;
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let Some(coordinator) = me.upgrade() else {
                    return;
                };
                let writes = if ready {
                    yukon_telemetry::counts::counting_under(consent.clone(), || {
                        (job.work)(&coordinator)
                    })
                } else {
                    Err(NOT_OPEN.to_owned())
                };
                drop(coordinator);
                let (landed, problems) = match writes {
                    Ok(writes) => writes.await,
                    Err(problem) => (0, vec![problem]),
                };
                if let Some(kind) = job.kind {
                    let tally = tallies.entry(kind).or_default();
                    tally.done += landed;
                    tally.problems.extend(problems);
                    if let Some(left) = pending.get_mut(kind) {
                        *left -= 1;
                        if *left == 0
                            && !cancel.load(Ordering::Acquire)
                            && let Some(coordinator) = me.upgrade()
                        {
                            coordinator.update_import(run, |progress| {
                                publish_ready(progress, &tallies, &pending)
                            });
                        }
                    }
                }
            }
            if cancel.load(Ordering::Acquire) {
                return;
            }
            if let Some(coordinator) = me.upgrade() {
                let addresses = addresses_landed.get();
                coordinator.update_import(run, |progress| progress.addresses = addresses);
                coordinator.restore_sessions(run, sessions, &mut tallies, &linked);
                coordinator.finish_import(run, &cancel, tallies, listing, adoption, consent);
            }
        });
    }

    fn restore_sessions(
        &self,
        run: u64,
        sessions: Vec<super::super::session_tabs::Session>,
        tallies: &mut std::collections::HashMap<&'static str, Tally>,
        linked: &[&'static str],
    ) {
        if sessions.is_empty() {
            return;
        }
        let mut summary = yukon_ui::host_data::ImportedSession::default();
        let tally = tallies.entry("tabs").or_default();
        for session in sessions {
            if !self
                .import_progress()
                .is_some_and(|p| p.run == run && !p.finished)
            {
                return;
            }
            tally.done += self.import_session_windows(&session, &mut summary);
        }
        let lost = std::mem::take(&mut self.bridge.lock().import_tabs_lost);
        if lost != 0 {
            tally
                .problems
                .push(format!("{} couldn't be added.", plural(lost, "tab")));
        }
        link_tab_totals(tallies, linked);
        self.update_import(run, |progress| progress.session = summary);
    }

    fn import_target_ready(&self, profile: &ProfileId, bookmarks: bool) -> Option<bool> {
        let state = self.store.snapshot();
        if self.engine().is_none() || state.profile(profile.as_str()).is_none() {
            return Some(false);
        }
        let _ = self.resolve_profile(profile);
        self.service_profile_dir(profile)?;
        if bookmarks && !self.engine_bookmarks_read(&state.engine_profile(profile)) {
            return None;
        }
        Some(true)
    }

    fn finish_import(
        &self,
        run: u64,
        cancel: &Arc<AtomicBool>,
        tallies: std::collections::HashMap<&'static str, Tally>,
        listing: Option<yukon_ui::host_data::ExtensionListing>,
        adoption: EngineAdoption,
        consent: Option<yukon_telemetry::Consent>,
    ) {
        if cancel.load(Ordering::Acquire) {
            return;
        }
        let notice = self.adopt_imported_engine(adoption, consent.as_ref());
        yukon_telemetry::counts::counting_under(consent, || {
            count_finished_import(&tallies, listing.as_ref())
        });
        self.update_import(run, |progress| {
            progress.search_engine = notice.clone();
            publish_ready(progress, &tallies, &Default::default());
            progress.extensions = listing;
            progress.finished = true;
        });
        let mut bridge = self.bridge.lock();
        if bridge
            .import
            .as_ref()
            .is_some_and(|progress| progress.run == run)
        {
            bridge.import_cancel = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use yukon_ui::host_data::{ImportProgress, ImportStage};

    #[test]
    fn transfer_publishes_a_category_only_after_its_last_profile() {
        let mut progress = ImportProgress::new(
            1,
            "Chrome",
            vec![
                ImportStage::new("bookmarks", "Bookmarks"),
                ImportStage::new("history", "History"),
            ],
        );
        start_stages(&mut progress.stages);
        let tallies = HashMap::from([
            (
                "bookmarks",
                Tally {
                    done: 20,
                    problems: Vec::new(),
                },
            ),
            (
                "history",
                Tally {
                    done: 10,
                    problems: vec!["unavailable".into()],
                },
            ),
        ]);
        publish_ready(&mut progress, &tallies, &HashMap::from([("history", 1)]));
        assert_eq!(progress.stages[0].state, StageState::Done);
        assert_eq!(progress.stages[0].done, 20);
        assert_eq!(progress.stages[1].state, StageState::Running);
        assert!(!progress.finished);
        let mut cancelled = progress.clone();
        cancelled.fail("Cancelled".into());
        let snapshot = cancelled.clone();
        publish_ready(&mut cancelled, &tallies, &HashMap::new());
        assert_eq!(cancelled, snapshot);
        publish_ready(&mut progress, &tallies, &HashMap::new());
        assert!(matches!(progress.stages[1].state, StageState::Failed(_)));
        assert_eq!(progress.stages[1].done, 10);
    }
}
