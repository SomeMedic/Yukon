use std::sync::{Arc, Weak};

use futures::channel::oneshot;
use futures::{StreamExt, future, stream};
use yukon_engine::{BrowserEngine, EngineTabId};
use yukon_state::model::PageEngine;
use yukon_state::tabs::Tab;
use yukon_state::{BrowserState, ProfileId, SplitId, TabId, WindowId};

use super::super::safe_url;
use super::page::Page;
use super::{Link, repaint};
use crate::coordinator::AppCoordinator;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct Source {
    pub tab: TabId,
    pub engine: EngineTabId,
    pub url: String,
    generation: u64,
    navigation: u64,
    document: u64,
}

impl Source {
    pub fn new(app: &AppCoordinator, state: &BrowserState, tab: &Tab) -> Option<Self> {
        if tab.is_incognito()
            || tab.live.peek
            || tab.live.discarded
            || tab.live.loading
            || !safe_url(&tab.url)
            || yukon_state::engines::page_engine_of(state, tab) != PageEngine::Chromium
        {
            return None;
        }
        Some(Self {
            tab: tab.id.clone(),
            engine: app.engine_tab(&tab.id)?,
            url: tab.url.clone(),
            generation: tab.profile_generation,
            navigation: tab.page.navigation_seq()?,
            document: app.bridge.lock().readers.document(&tab.id),
        })
    }

    fn listed(&self, browser: &BrowserState, window: &WindowId, profile: &ProfileId) -> bool {
        browser.tab(self.tab.as_str()).is_some_and(|tab| {
            &tab.window_id == window
                && &tab.profile_id == profile
                && tab.profile_generation == self.generation
                && !tab.is_incognito()
                && tab.url == self.url
                && tab.page.navigation_seq() == Some(self.navigation)
                && !tab.live.loading
                && !tab.live.peek
                && !tab.live.discarded
        })
    }

    fn live(&self, app: &AppCoordinator) -> bool {
        app.engine_tab(&self.tab) == Some(self.engine)
            && app.bridge.lock().readers.document(&self.tab) == self.document
    }
}

pub(super) struct Pair {
    pub window: WindowId,
    pub profile: ProfileId,
    pub split: SplitId,
    pub sources: [Source; 2],
    pub serial: u64,
}

impl Pair {
    pub fn listed(&self, browser: &BrowserState) -> bool {
        browser.profile(self.profile.as_str()).is_some()
            && browser
                .window(self.window.as_str())
                .is_some_and(|w| w.kind.is_saved())
            && browser.split(self.split.as_str()).is_some_and(|split| {
                split.window_id == self.window
                    && split.pane_count() == 2
                    && self.sources.iter().all(|s| {
                        split.contains(s.tab.as_str())
                            && s.listed(browser, &self.window, &self.profile)
                    })
            })
    }

    fn visible(&self, app: &AppCoordinator) -> Option<bool> {
        let browser = app.shown_state();
        if !self.listed(&browser) || !self.sources.iter().all(|s| s.live(app)) {
            return None;
        }
        let state = app.fieldkit.scroll.lock();
        let link = state.links.get(&self.split)?;
        if self.serial != link.pair.serial {
            return None;
        }
        Some(
            browser
                .active_tab(self.window.as_str())
                .is_some_and(|tab| self.sources.iter().any(|s| s.tab == tab.id)),
        )
    }

    async fn sync(
        &self,
        app: &Weak<AppCoordinator>,
        engine: &dyn BrowserEngine,
        pages: &[Page; 2],
    ) -> Option<()> {
        if self.visible(app.upgrade()?.as_ref())?
            && let Some(ratio) = pages[0].start.ratio
        {
            pages[1].apply(engine, 0, ratio).await?;
        }
        let events = |index: usize| {
            stream::unfold(0, move |version| async move {
                let sample = pages[index].wait(engine, version).await;
                Some(((index, sample), sample.map_or(version, |s| s.version)))
            })
        };
        let events = stream::select(events(0), events(1));
        futures::pin_mut!(events);
        let mut versions = [0, 0];
        while let Some((source, Some(sample))) = events.next().await {
            let visible = self.visible(app.upgrade()?.as_ref())?;
            if sample.version == versions[source] {
                continue;
            }
            versions[source] = sample.version;
            if visible && let Some(ratio) = sample.ratio {
                let target = 1 - source;
                pages[target].apply(engine, versions[target], ratio).await?;
            }
        }
        None
    }

    pub fn start(self, app: &AppCoordinator, engine: Arc<dyn BrowserEngine>, pages: [Page; 2]) {
        let pair = Arc::new(self);
        let (stop, cancellation) = oneshot::channel::<()>();
        app.fieldkit.scroll.lock().links.insert(
            pair.split.clone(),
            Link {
                pair: pair.clone(),
                _stop: stop,
            },
        );
        repaint(app, &pair.window);
        let weak = app.weak();
        app.spawn_uncounted(async move {
            {
                let sync = pair.sync(&weak, engine.as_ref(), &pages);
                futures::pin_mut!(sync);
                let _ = future::select(cancellation, sync).await;
            }
            if let Some(app) = weak.upgrade() {
                app.fieldkit.scroll.lock().forget(&pair.split, pair.serial);
                repaint(&app, &pair.window);
            }
            futures::join!(
                pages[0].stop(engine.as_ref()),
                pages[1].stop(engine.as_ref())
            );
        });
    }
}
