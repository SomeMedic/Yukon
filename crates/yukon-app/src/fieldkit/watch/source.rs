use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use yukon_engine::EngineTabId;
use yukon_state::{ProfileId, TabId, tabs::Tab};

use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};

use super::super::safe_url;

const PAGE: &str = include_str!("page.js");
const WORLD: PageWorld = PageWorld {
    name: "Yukon Page Fragments",
    deadline: Duration::from_millis(1500),
};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct Source {
    pub profile: ProfileId,
    tab: TabId,
    generation: u64,
    page: EngineTabId,
    url: String,
}

impl Source {
    pub fn open(app: &AppCoordinator, profile: &ProfileId, tab: &Tab) -> Option<Self> {
        if !eligible(profile, tab) {
            return None;
        }
        Some(Self {
            profile: profile.clone(),
            tab: tab.id.clone(),
            generation: tab.profile_generation,
            page: app.engine_tab(&tab.id)?,
            url: tab.url.clone(),
        })
    }

    pub fn host(&self) -> String {
        url::Url::parse(&self.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default()
    }

    fn matches(&self, tab: &Tab, page: Option<EngineTabId>) -> bool {
        page == Some(self.page)
            && tab.id == self.tab
            && tab.profile_generation == self.generation
            && tab.url == self.url
            && eligible(&self.profile, tab)
    }

    fn document(&self, app: &AppCoordinator) -> Option<(u64, u64)> {
        let browser = app.shown_state();
        browser.profile(self.profile.as_str())?;
        let tab = browser.tab(self.tab.as_str())?;
        browser.window(tab.window_id.as_str())?;
        if !self.matches(tab, app.engine_tab(&self.tab)) {
            return None;
        }
        Some((
            tab.page.nav_seq,
            app.bridge.lock().readers.document(&self.tab),
        ))
    }

    pub async fn read(&self, app: &AppCoordinator, last: Option<&Sample>) -> Option<Sample> {
        let document = self.document(app)?;
        let engine = app.engine()?;
        let args = json!({"url": self.url, "parts": last.map(|s| &s.parts)});
        let code = format!("({PAGE})({args})");
        let (value, _) = evaluate_in_world(&*engine, self.page, None, WORLD, &code).await;
        if self.document(app)? != document {
            return None;
        }
        let sample = Sample::parse(value?.as_str()?)?;
        if last.is_some_and(|before| !sample.same_fragment(before)) {
            return None;
        }
        Some(sample)
    }
}

fn eligible(profile: &ProfileId, tab: &Tab) -> bool {
    &tab.profile_id == profile
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.page.has_page()
        && safe_url(&tab.url)
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sample {
    pub text: String,
    parts: Vec<Part>,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Part {
    root: String,
    path: Vec<u16>,
    tag: String,
    image: bool,
    start: u32,
    tail: u32,
}

impl Sample {
    pub fn parse(value: &str) -> Option<Self> {
        if value.len() > 16_384 {
            return None;
        }
        let sample: Self = serde_json::from_str(value).ok()?;
        let valid = !sample.text.trim().is_empty()
            && sample.text.encode_utf16().count() <= 512
            && !sample.text.chars().any(|ch| {
                ch.is_control() || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
            && (1..=16).contains(&sample.parts.len())
            && sample.parts.iter().all(|part| {
                part.root.encode_utf16().count() <= 96
                    && part.path.len() <= 48
                    && part.path.iter().all(|i| *i < 4096)
                    && (1..=64).contains(&part.tag.len())
                    && part.start <= 65_536
                    && part.tail <= 65_536
            });
        valid.then_some(sample)
    }

    pub fn same_fragment(&self, other: &Self) -> bool {
        self.parts == other.parts
    }
}

#[cfg(test)]
impl Source {
    pub(super) fn fixture(profile: &ProfileId, id: u64) -> Self {
        Self {
            profile: profile.clone(),
            tab: TabId::new(format!("t{id}")),
            generation: 0,
            page: EngineTabId::from_raw(id).unwrap(),
            url: "https://example.org/store?q=private-query".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yukon_state::WindowId;

    #[test]
    fn only_a_live_matching_tab_can_supply_the_fragment() {
        let window = WindowId::new("main");
        let profile = ProfileId::default_profile();
        let source = Source::fixture(&profile, 1);
        for mask in 0..2048 {
            let mut tab = Tab::new(
                source.tab.clone(),
                window.clone(),
                profile.clone(),
                &source.url,
                1,
            );
            if mask & 1 != 0 {
                tab.id = TabId::new("other");
            }
            if mask & 2 != 0 {
                tab.profile_id = ProfileId::new("work");
            }
            if mask & 4 != 0 {
                tab.url.push_str("#changed");
            }
            if mask & 8 != 0 {
                tab.profile_generation += 1;
            }
            if mask & 16 != 0 {
                tab.profile_id = ProfileId::incognito(&window, &profile);
            }
            tab.live.peek = mask & 32 != 0;
            tab.live.discarded = mask & 64 != 0;
            tab.live.loading = mask & 128 != 0;
            let page = EngineTabId::from_raw(if mask & 256 != 0 { 2 } else { 1 });
            if mask & 512 != 0 {
                tab.live.ghost_url = Some(source.url.clone());
            }
            if mask & 1024 != 0 {
                tab.page = yukon_state::model::TabPage::ASLEEP;
            }
            assert_eq!(source.matches(&tab, page), mask == 0, "case {mask}");
            assert!(!source.matches(&tab, None));
        }
    }
}
