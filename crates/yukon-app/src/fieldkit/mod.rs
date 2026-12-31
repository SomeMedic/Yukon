use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use futures::channel::oneshot;
use parking_lot::Mutex;
use yukon_state::windows::{ToastKind, WindowKind};
use yukon_state::{Action, BrowserState, ProfileId, Topics, Update};
use yukon_ui::fieldkit::{Home, Origin, Panel, Request, Row, Tool};
use yukon_ui::i18n::t;

use crate::coordinator::AppCoordinator;

mod accounts;
mod ambient;
mod assets;
mod atmosphere;
mod benches;
mod branch;
mod cinema;
mod cite;
mod cleaner;
mod collections;
mod convert;
mod curtain;
mod diff;
mod environments;
mod find;
pub(crate) mod gestures;
mod ghost;
mod islands;
mod json;
mod localhost;
mod lock;
mod marker;
mod mixer;
mod notes;
pub(crate) mod ocr;
mod pairs;
mod parking;
mod permissions;
mod privacy;
mod requests;
mod reset;
mod responsive;
mod scroll;
mod shelf;
mod shot;
mod snapshots;
mod spatial;
mod stack;
#[cfg(test)]
mod tests;
mod timeline;
mod trail;
mod watch;

#[derive(Default)]
pub(crate) struct Kit {
    accounts: Mutex<accounts::State>,
    curtain: Mutex<curtain::State>,
    lock: Mutex<lock::State>,
    reset: Mutex<reset::State>,
    benches: Mutex<benches::State>,
    branch: Mutex<branch::State>,
    islands: Mutex<islands::State>,
    scroll: Mutex<scroll::State>,
    stack: Mutex<stack::State>,
    timeline: Mutex<timeline::State>,
    trail: Mutex<trail::State>,
    watch: Mutex<watch::State>,
    find: Mutex<find::State>,
    ghost: Mutex<ghost::State>,
    snapshots: Mutex<snapshots::State>,
    convert: Mutex<convert::State>,
    marker: Mutex<marker::State>,
    cite: Mutex<cite::State>,
    localhost: Mutex<localhost::State>,
    environments: Mutex<environments::State>,
    responsive: Mutex<responsive::State>,
    diff: Mutex<diff::State>,
    json: Mutex<json::State>,
    requests: Mutex<requests::State>,
    assets: Mutex<assets::State>,
    cleaner: Mutex<cleaner::State>,
    collections: Mutex<collections::State>,
    pairs: Mutex<pairs::State>,
    snooze: Mutex<parking::snooze::Timer>,
    mixer: Mutex<mixer::State>,
    notes: Mutex<notes::State>,
    shelf: Mutex<shelf::State>,
    epoch: AtomicU64,
    scheduled: AtomicBool,
}

pub(crate) fn start_snooze(app: &AppCoordinator) {
    if !app.holds_windows() && !app.is_shutting_down() {
        parking::snooze::start(app);
    }
}

pub(crate) fn safe_url(url: &str) -> bool {
    url.len() <= 8192
        && (url.starts_with("https://") || url.starts_with("http://"))
        && !url.contains(['\\', ' '])
        && !url.chars().any(char::is_control)
        && url::Url::parse(url)
            .is_ok_and(|u| u.has_host() && u.username().is_empty() && u.password().is_none())
}

fn valid(state: &BrowserState, origin: &Origin) -> bool {
    !origin.profile.is_incognito()
        && state.profiles.contains_key(&origin.profile)
        && state
            .window(origin.window.as_str())
            .is_some_and(|w| w.kind == WindowKind::Main && w.profile_id == origin.profile)
        && state.active_tab(origin.window.as_str()).is_some_and(|tab| {
            tab.id == origin.tab
                && tab.profile_id == origin.profile
                && !tab.is_incognito()
                && !tab.live.peek
        })
}

struct WatchGuard(std::sync::Weak<AppCoordinator>);

impl Drop for WatchGuard {
    fn drop(&mut self) {
        if let Some(app) = self.0.upgrade() {
            app.fieldkit.scheduled.store(false, Ordering::Release);
        }
    }
}

impl Kit {
    fn generation(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    fn clear(&self, remove: impl Fn(&ProfileId) -> bool) {
        islands::clear(&mut self.islands.lock(), &remove);
        stack::clear(&mut self.stack.lock(), &remove);
        branch::clear(&mut self.branch.lock(), &remove);
        scroll::clear(&mut self.scroll.lock(), &remove);
        timeline::clear(&mut self.timeline.lock(), &remove);
        trail::clear(&mut self.trail.lock(), &remove);
        watch::clear(&mut self.watch.lock(), &remove);
        find::clear(&mut self.find.lock(), &remove);
        marker::clear(&mut self.marker.lock(), &remove);
        cite::clear(&mut self.cite.lock(), &remove);
        localhost::clear(&mut self.localhost.lock(), &remove);
        environments::clear(&mut self.environments.lock(), &remove);
        responsive::clear(&mut self.responsive.lock(), &remove);
        diff::clear(&mut self.diff.lock(), &remove);
        json::clear(&mut self.json.lock(), &remove);
        requests::clear(&mut self.requests.lock(), &remove);
        assets::clear(&mut self.assets.lock(), &remove);
        reset::clear(&mut self.reset.lock(), &remove);
        cleaner::clear(&mut self.cleaner.lock(), &remove);
        collections::clear(&mut self.collections.lock(), &remove);
        mixer::clear(&mut self.mixer.lock(), &remove);
        notes::clear(&mut self.notes.lock(), &remove);
        shelf::clear(&mut self.shelf.lock(), &remove);
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn observe(&self, app: &AppCoordinator) {
        if app.holds_windows() {
            return;
        }
        let state = &app.shown_state();
        let now = yukon_state::store::now_ms();
        marker::observe(app, state);
        responsive::observe(app, state);
        json::observe(app, state);
        notes::observe(app);
        start_snooze(app);
        timeline::observe_timeline(&mut self.timeline.lock(), state, now);
        trail::observe_trail(&mut self.trail.lock(), state, now);
    }

    pub(crate) fn updated(&self, app: &AppCoordinator, update: &Update) {
        lock::updated(app, update);
        let changes = &update.changes;
        let state = &update.state;
        let removed = changes.topics.contains(Topics::PROFILES)
            && changes
                .profiles
                .iter()
                .any(|id| !state.profiles.contains_key(id));
        if removed {
            parking::prune(app);
        }
        if changes
            .topics
            .intersects(Topics::FOCUS | Topics::WINDOWS | Topics::PROFILES)
        {
            start_snooze(app);
        }
        if removed || !changes.history_deleted_profiles.is_empty() {
            let owners = changes
                .history_deleted_profiles
                .iter()
                .map(|profile| state.engine_profile(profile))
                .collect::<std::collections::HashSet<_>>();
            self.clear(|profile| {
                !state.profiles.contains_key(profile)
                    || owners.contains(&state.engine_profile(profile))
            });
            app.mark_dirty();
            return;
        }
        if changes.topics.intersects(
            Topics::WINDOWS | Topics::TABS | Topics::PROFILES | Topics::SPLITS | Topics::LIVE,
        ) {
            scroll::observe(&mut self.scroll.lock(), state);
            if mixer::observe(&mut self.mixer.lock(), state) {
                app.mark_dirty();
            }
            marker::observe(app, state);
            responsive::observe(app, state);
            json::observe(app, state);
        }
        if changes.progress_only || changes.page_details_only || app.holds_windows() {
            return;
        }
        let state = &app.shown_state();
        let common = Topics::HISTORY | Topics::PROFILES | Topics::WINDOWS | Topics::TABS;
        let now = yukon_state::store::now_ms();
        if changes
            .topics
            .intersects(common | Topics::GROUPS | Topics::SPLITS | Topics::FOCUS)
        {
            notes::observe(app);
            timeline::observe_timeline(&mut self.timeline.lock(), state, now);
        }
        if changes.topics.intersects(common | Topics::LIVE) {
            branch::observe(&mut self.branch.lock(), state);
            stack::observe(&mut self.stack.lock(), state);
            trail::observe_trail(&mut self.trail.lock(), state, now);
        }
    }
}

impl AppCoordinator {
    pub(crate) fn linked_split(
        &self,
        window: &yukon_state::WindowId,
        split: &yukon_state::SplitId,
    ) -> bool {
        scroll::linked(&self.fieldkit.scroll.lock(), window, split)
    }

    pub(crate) fn unlink_split(
        &self,
        window: &yukon_state::WindowId,
        split: &yukon_state::SplitId,
    ) {
        scroll::unlink(self, window, split);
    }

    pub(crate) fn home_tools(&self, origin: &Origin) -> Home {
        let state = self.shown_state();
        if !valid(&state, origin)
            || self.curtain_active()
            || self.private_lock(&origin.window).is_some()
        {
            return Home::default();
        }
        Home {
            generation: self.fieldkit.generation(),
            compare: diff::resume(self, origin),
            tiles: if state.tabs[&origin.tab].shows_new_tab() {
                watch::tiles(&self.fieldkit.watch.lock(), &origin.profile)
            } else {
                Vec::new()
            },
        }
    }

    fn accepts_tool(&self, request: &Request) -> bool {
        let state = self.shown_state();
        request.generation == self.fieldkit.generation()
            && request.action.len() <= 16384
            && request.input.len() <= 8192
            && valid(&state, &request.origin)
            && !self.curtain_active()
            && self.private_lock(&request.origin.window).is_none()
            && state.tabs[&request.origin.tab].page.nav_seq == request.navigation
    }

    pub(crate) fn run_tool(&self, request: Request) -> oneshot::Receiver<Panel> {
        let (mut sender, receiver) = oneshot::channel();
        let weak = self.weak();
        self.spawn(async move {
            let Some(app) = weak.upgrade() else { return };
            if sender.is_canceled() || !app.accepts_tool(&request) {
                let _ = sender.send(Panel::new(t("Reopen this tool from the compass.")));
                return;
            }
            let tool = request.tool;
            let w = &request.origin.window;
            let p = &request.origin.profile;
            let a = &request.action;
            let q = &request.input;
            let panel = match tool {
                Tool::Gestures => gestures::run(&app, &request),
                Tool::Cinema => cinema::run(&app, &request).await,
                Tool::Spatial => spatial::run(&app, &request).await,
                Tool::Snooze => parking::snooze::run(&app, &request).await,
                Tool::Pairs => pairs::run(&app, &request).await,
                Tool::Collections => collections::run(&app, &request).await,
                Tool::Mixer => mixer::run(&app, w, p, tool, a, q).await,
                Tool::Ocr | Tool::Shot => shot::run(&app, w, p, tool, a, q).await,
                Tool::Convert => convert::run(&app, w, p, tool, a, q).await,
                Tool::Shelf => shelf::run(&app, w, p, tool, a, q).await,
                Tool::Notes => notes::run(&app, w, p, tool, a, q).await,
                Tool::Marker => marker::run(&app, w, p, tool, a, q).await,
                Tool::Cite => cite::run(&app, w, p, tool, a, q).await,
                Tool::Localhost => localhost::run(&app, w, p, tool, a, q).await,
                Tool::Environments => environments::run(&app, w, p, tool, a, q).await,
                Tool::Responsive => {
                    let capture = responsive::run(&app, w, p, tool, a, q);
                    match futures::future::select(
                        std::pin::pin!(capture),
                        std::pin::pin!(sender.cancellation()),
                    )
                    .await
                    {
                        futures::future::Either::Left((panel, _)) => panel,
                        futures::future::Either::Right(_) => return,
                    }
                }
                Tool::Diff => diff::run(&app, w, p, tool, a, q).await,
                Tool::Json => json::run(&app, w, p, tool, a, q).await,
                Tool::Requests => requests::run(&app, w, p, tool, a, q).await,
                Tool::Assets => assets::run(&app, w, p, tool, a, q).await,
                Tool::Privacy => privacy::run(&app, w, p, tool, a, q).await,
                Tool::Permissions => permissions::run(&app, w, p, tool, a, q).await,
                Tool::Curtain => curtain::run(&app, &request).await,
                Tool::Reset => reset::run(&app, &request, &sender).await,
                Tool::Lock => lock::run(&app, &request, &sender).await,
                Tool::Landscapes | Tool::Weather | Tool::Ambient | Tool::Wheel => {
                    atmosphere::run(&app, &request)
                }
                Tool::Cleaner => cleaner::run(&app, w, p, tool, a, q).await,
                Tool::Accounts => accounts::run(&app, w, p, tool, a, q).await,
                Tool::Benches => benches::run(&app, w, p, tool, a, q).await,
                Tool::Branch => branch::run(&app, w, p, tool, a, q).await,
                Tool::Islands => islands::run(&app, w, p, tool, a, q).await,
                Tool::Parking => parking::run(&app, w, p, tool, a, q).await,
                Tool::Scroll => scroll::run(&app, w, p, tool, a, q).await,
                Tool::Stack => stack::run(&app, w, p, tool, a, q).await,
                Tool::Timeline => timeline::run(&app, w, p, tool, a, q).await,
                Tool::Tiles | Tool::Radar => watch::run(&app, w, p, tool, a, q).await,
                Tool::Trail => trail::run(&app, w, p, tool, a, q).await,
                Tool::Find => find::run(&app, w, p, tool, a, q).await,
                Tool::Ghost => ghost::run(&app, w, p, tool, a, q).await,
                Tool::Snapshots => snapshots::run(&app, w, p, tool, a, q).await,
            };
            if matches!(tool, Tool::Tiles | Tool::Radar) {
                app.schedule_watches();
                app.refresh_tiles();
            }
            if app.accepts_tool(&request) {
                let _ = sender.send(panel);
            }
        });
        receiver
    }

    fn refresh_tiles(&self) {
        let state = self.shown_state();
        for id in state.window_order.iter() {
            if state
                .active_tab(id.as_str())
                .is_some_and(|tab| !tab.is_incognito() && tab.shows_new_tab())
            {
                self.touch(id.clone());
            }
        }
        self.wake();
    }

    fn schedule_watches(&self) {
        let Some(executor) = self.background_executor.get().cloned() else {
            return;
        };
        if !watch::active(&self.fieldkit.watch.lock())
            || self.fieldkit.scheduled.swap(true, Ordering::AcqRel)
        {
            return;
        }
        let weak = self.weak();
        self.spawn_uncounted(async move {
            let _running = WatchGuard(weak.clone());
            loop {
                executor.timer(Duration::from_secs(15)).await;
                let Some(app) = weak.upgrade() else {
                    return;
                };
                if !watch::active(&app.fieldkit.watch.lock()) {
                    return;
                }
                let epoch = app.fieldkit.generation();
                let notices = watch::tick(&app).await;
                if epoch != app.fieldkit.generation() {
                    continue;
                }
                app.refresh_tiles();
                for (profile, message) in notices {
                    let state = app.shown_state();
                    let window = state
                        .focus_order
                        .iter()
                        .chain(state.window_order.iter())
                        .find(|id| {
                            state.window(id.as_str()).is_some_and(|w| {
                                w.profile_id == profile && w.kind == WindowKind::Main
                            }) && state
                                .active_tab(id.as_str())
                                .is_some_and(|tab| !tab.is_incognito() && tab.profile_id == profile)
                        });
                    if let Some(id) = window {
                        let toast = yukon_ui::popovers::toast::toast(
                            message,
                            ToastKind::Info,
                            None,
                            yukon_state::store::now_ms(),
                        );
                        app.dispatch_quietly(Action::PushToast {
                            window: id.clone(),
                            toast,
                        });
                    }
                }
            }
        });
    }
}

impl yukon_ui::fieldkit::WindowTools for AppCoordinator {
    fn atmosphere(&self, profile: &ProfileId) -> yukon_ui::fieldkit::Atmosphere {
        AppCoordinator::atmosphere(self, profile)
    }

    fn cinema_video(&self, origin: Origin, navigation: u64) -> yukon_ui::fieldkit::CinemaSample {
        AppCoordinator::cinema_video(self, origin, navigation)
    }

    fn sample_ambient(
        &self,
        origin: yukon_ui::fieldkit::Origin,
        navigation: u64,
    ) -> yukon_ui::fieldkit::AmbientSample {
        self.ambient_colors(origin, navigation)
    }

    fn curtain(&self, window: &yukon_state::WindowId) -> Option<yukon_ui::fieldkit::Curtain> {
        AppCoordinator::curtain(self, window)
    }

    fn end_curtain(&self) {
        AppCoordinator::end_curtain(self);
    }

    fn private_lock(
        &self,
        window: &yukon_state::WindowId,
    ) -> Option<yukon_ui::fieldkit::LockScope> {
        AppCoordinator::private_lock(self, window)
    }

    fn protect_tab_details(&self, state: Arc<BrowserState>) -> Arc<BrowserState> {
        lock::protect_tab_details(state)
    }

    fn private_tab_locked(&self, tab: &yukon_state::TabId) -> bool {
        AppCoordinator::private_tab_locked(self, tab)
    }

    fn unlock_private(&self, window: &yukon_state::WindowId) -> oneshot::Receiver<bool> {
        AppCoordinator::unlock_private(self, window)
    }
}
