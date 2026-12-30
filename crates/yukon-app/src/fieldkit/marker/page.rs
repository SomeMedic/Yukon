use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::Arc;
use std::time::Duration;

use futures::{StreamExt, stream};
use serde_json::{Value, json};
use uuid::Uuid;
use yukon_engine::{EngineProfileId, EngineTabId};
use yukon_state::model::PageEngine;
use yukon_state::tabs::{SecurityState, Tab};
use yukon_state::windows::WindowKind;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};

use super::State;
use super::archive::{Anchor, Library, Owner, allowed, library};
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};

const WORLD: PageWorld = PageWorld {
    name: "Yukon Text Highlights",
    deadline: Duration::from_secs(2),
};
pub(super) const SCRIPT: &str = include_str!("page.js");

pub(super) fn ready(tab: &Tab, profile: &ProfileId) -> bool {
    tab.profile_id == *profile
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.page.has_page()
        && tab.live.security != SecurityState::Dangerous
}

#[derive(Eq, PartialEq, Hash)]
pub(super) struct Source {
    pub tab: TabId,
    pub url: String,
    owner: Owner,
    window: WindowId,
    engine: EngineTabId,
    identity: EngineProfileId,
    generation: u64,
    navigation: u64,
    document: u64,
}

impl Source {
    pub fn current(app: &AppCoordinator, tab: &TabId, owner: &Owner) -> Option<Self> {
        let state = app.shown_state();
        let listed = state.tab(tab.as_str())?;
        let window = state.window(listed.window_id.as_str())?;
        if window.kind != WindowKind::Main
            || window.profile_id != owner.profile
            || !ready(listed, &owner.profile)
            || !allowed(&listed.url)
            || Owner::from(&state, &owner.profile).as_ref() != Some(owner)
            || yukon_state::engines::page_engine_of(&state, listed) != PageEngine::Chromium
        {
            return None;
        }
        let engine = app.engine()?;
        let id = app.engine_tab(tab)?;
        let identity = app.engine_profile(&owner.profile)?;
        let profile = engine.profile_info(identity).ok()?;
        let info = engine.tab_info(id).ok()?;
        if profile.off_the_record
            || profile.destroyed
            || info.profile != Some(identity)
            || info.closed
            || info.discarded
            || info.frozen
            || (!info.committed_url.is_empty() && info.committed_url != listed.url)
        {
            return None;
        }
        Some(Self {
            tab: tab.clone(),
            url: listed.url.clone(),
            owner: owner.clone(),
            window: window.id.clone(),
            engine: id,
            identity,
            generation: listed.profile_generation,
            navigation: listed.page.nav_seq,
            document: app.bridge.lock().readers.document(tab),
        })
    }

    pub fn token(&self, app: &AppCoordinator) -> u64 {
        app.fieldkit.marker.lock().tokens.hash_one(self)
    }

    async fn call(&self, app: &AppCoordinator, args: Value) -> Option<Value> {
        let engine = app.engine()?;
        let script = format!("({SCRIPT})({args})");
        if Self::current(app, &self.tab, &self.owner)? != *self {
            return None;
        }
        let (reply, _) =
            evaluate_in_world(engine.as_ref(), self.engine, None, WORLD, &script).await;
        if Self::current(app, &self.tab, &self.owner)? != *self {
            return None;
        }
        reply
    }

    pub async fn capture(&self, app: &AppCoordinator) -> Option<Anchor> {
        let result = self.call(app, json!({"url": self.url})).await?;
        let anchor: Anchor = serde_json::from_value(result).ok()?;
        anchor.valid().then_some(anchor)
    }

    async fn paint(
        &self,
        app: &AppCoordinator,
        book: &Arc<Library>,
        jump: Option<Uuid>,
    ) -> Option<()> {
        let serial = {
            let mut state = app.fieldkit.marker.lock();
            if !Arc::ptr_eq(book, state.books.get(&self.owner)?) {
                return None;
            }
            state.serial += 1;
            state.serial
        };
        let marks = book
            .marks
            .iter()
            .filter(|mark| mark.url == self.url)
            .map(|mark| json!({"id": mark.id, "anchor": mark.anchor, "color": mark.color}))
            .collect::<Vec<_>>();
        let result = self
            .call(
                app,
                json!({"url": self.url, "marks": marks, "serial":serial, "jump":jump}),
            )
            .await?;
        result.as_array()?;
        let mut state = app.fieldkit.marker.lock();
        if Arc::ptr_eq(book, state.books.get(&self.owner)?) {
            if marks.is_empty() {
                state.installed.remove(&self.tab);
            } else {
                state.installed.insert(
                    self.tab.clone(),
                    (self.owner.profile.clone(), self.url.clone()),
                );
            }
        }
        Some(())
    }
}

pub(super) async fn refresh(app: &AppCoordinator, owner: &Owner, book: &Arc<Library>, url: &str) {
    let state = app.shown_state();
    let tabs = state
        .tabs
        .values()
        .filter(|t| t.profile_id == owner.profile && t.url == url);
    stream::iter(tabs)
        .for_each_concurrent(4, |tab| async move {
            if let Some(source) = Source::current(app, &tab.id, owner) {
                source.paint(app, book, None).await;
            }
        })
        .await;
}

pub(super) struct Jump {
    pub owner: Owner,
    pub url: String,
    pub id: Uuid,
}

fn visible(app: &AppCoordinator, state: &State) -> HashMap<TabId, (ProfileId, u64)> {
    let browser = app.shown_state();
    let mut visible = HashMap::new();
    for window in browser.windows.values() {
        let Some(active) = browser.active_tab(window.id.as_str()) else {
            continue;
        };
        if window.kind != WindowKind::Main || window.profile_id.is_incognito() {
            continue;
        }
        let tabs = browser
            .split_of(active.id.as_str())
            .map(|s| s.tab_ids())
            .unwrap_or_else(|| vec![active.id.clone()]);
        for id in tabs {
            let Some(tab) = browser.tab(id.as_str()) else {
                continue;
            };
            if tab.window_id != window.id || !ready(tab, &window.profile_id) {
                continue;
            }
            let signature = state.tokens.hash_one((
                &tab.window_id,
                tab.profile_generation,
                tab.page.nav_seq,
                &tab.url,
                &tab.live.engine_tab_id,
            ));
            visible.insert(id, (tab.profile_id.clone(), signature));
        }
    }
    visible
}

async fn restore(app: &AppCoordinator, id: &TabId, stamp: &(ProfileId, u64)) {
    let browser = app.shown_state();
    let Some(tab) = browser.tab(id.as_str()) else {
        return;
    };
    if !ready(tab, &stamp.0) || !allowed(&tab.url) {
        return;
    }
    let Some(owner) = Owner::from(&browser, &stamp.0) else {
        return;
    };
    let Ok(book) = library(app, &owner, None).await else {
        return;
    };
    {
        let state = app.fieldkit.marker.lock();
        if state.visible.get(id) != Some(stamp)
            || (!state.installed.contains_key(id)
                && !book.marks.iter().any(|mark| mark.url == tab.url))
        {
            return;
        }
    }
    let Some(page) = Source::current(app, id, &owner) else {
        return;
    };
    let target = app
        .fieldkit
        .marker
        .lock()
        .jumps
        .remove(id)
        .filter(|jump| jump.owner == owner && jump.url == page.url)
        .map(|jump| jump.id);
    if tab.url == page.url {
        page.paint(app, &book, target).await;
    }
}

pub(in crate::fieldkit) fn observe(app: &AppCoordinator, browser: &BrowserState) {
    if app.config.data_dir.is_none() {
        return;
    }
    let mut state = app.fieldkit.marker.lock();
    state.installed.retain(|id, (profile, url)| {
        browser
            .tab(id.as_str())
            .is_some_and(|tab| &tab.profile_id == profile && &tab.url == url && !tab.is_incognito())
    });
    state.jumps.retain(|id, jump| {
        browser.tab(id.as_str()).is_some_and(|tab| {
            tab.profile_id == jump.owner.profile && tab.url == jump.url && !tab.is_incognito()
        })
    });
    let shown = visible(app, &state);
    let previous = std::mem::replace(&mut state.visible, shown);
    let State {
        visible, queued, ..
    } = &mut *state;
    for (id, stamp) in visible.iter() {
        if previous.get(id) == Some(stamp) || !queued.insert(id.clone()) {
            continue;
        }
        let id = id.clone();
        app.post_uncounted(move |app| {
            let stamp = {
                let mut state = app.fieldkit.marker.lock();
                state.queued.remove(&id);
                state.visible.get(&id).cloned()
            };
            let Some(stamp) = stamp else { return };
            let weak = app.weak();
            app.spawn_uncounted(async move {
                if let Some(app) = weak.upgrade() {
                    restore(&app, &id, &stamp).await;
                }
            });
        });
    }
}
