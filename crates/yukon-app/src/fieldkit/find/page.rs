use super::super::safe_url;
use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use yukon_engine::{EngineProfileId, EngineTabId, TabInfo};
use yukon_state::model::PageEngine;
use yukon_state::tabs::Tab;
use yukon_state::{ProfileId, TabId, WindowId};

const WORLD: PageWorld = PageWorld {
    name: "Yukon Universal Find",
    deadline: Duration::from_millis(1500),
};
const SCRIPT: &str = include_str!("page.js");

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Source {
    pub tab: TabId,
    pub window: WindowId,
    engine: EngineTabId,
    profile_generation: u64,
    document: u64,
    navigation: u64,
    url: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct Sample {
    start: usize,
    pub excerpt: String,
}

#[derive(Clone, Deserialize)]
pub(super) struct Page {
    revision: String,
    pub count: usize,
    pub clipped: bool,
    pub samples: Vec<Sample>,
}

impl Page {
    fn valid(
        &self,
        first: usize,
        limit: usize,
        expected: Option<&Self>,
        jump: Option<&Sample>,
    ) -> bool {
        self.count <= 350_000
            && !self.revision.is_empty()
            && self.revision.len() <= 64
            && (first == 0 || first < self.count)
            && self.samples.len() == self.count.saturating_sub(first).min(limit)
            && self.samples.iter().all(|sample| {
                sample.start < 350_000 && !sample.excerpt.is_empty() && sample.excerpt.len() <= 2048
            })
            && self
                .samples
                .windows(2)
                .all(|pair| pair[0].start < pair[1].start)
            && expected
                .is_none_or(|page| page.count == self.count && page.revision == self.revision)
            && jump.is_none_or(|target| self.samples.first() == Some(target))
    }
}

pub(super) fn eligible(tab: &Tab, profile: &ProfileId) -> bool {
    tab.profile_id == *profile
        && !tab.is_incognito()
        && !tab.live.peek
        && !tab.live.discarded
        && !tab.live.loading
        && tab.page.has_page()
        && safe_url(&tab.url)
}

fn live(info: &TabInfo, owner: EngineProfileId) -> bool {
    info.profile == Some(owner) && !info.closed && !info.discarded && !info.frozen
}

pub(super) fn owner(app: &AppCoordinator, profile: &ProfileId) -> Option<EngineProfileId> {
    if profile.is_incognito() {
        return None;
    }
    let owner = app.engine_profile(profile)?;
    let identity = app.engine()?.profile_info(owner).ok()?;
    (!identity.off_the_record && !identity.destroyed).then_some(owner)
}

impl Source {
    pub fn current(
        app: &AppCoordinator,
        tab: &TabId,
        profile: &ProfileId,
        owner: EngineProfileId,
    ) -> Option<Self> {
        let state = app.shown_state();
        let listed = state.tab(tab.as_str())?;
        state.window(listed.window_id.as_str())?;
        if !eligible(listed, profile)
            || yukon_state::engines::page_engine_of(&state, listed) != PageEngine::Chromium
        {
            return None;
        }
        let engine = app.engine()?;
        let id = app.engine_tab(tab)?;
        let info = engine.tab_info(id).ok()?;
        if app.engine_profile(profile) != Some(owner) || !live(&info, owner) {
            return None;
        }
        Some(Self {
            tab: tab.clone(),
            window: listed.window_id.clone(),
            engine: id,
            profile_generation: listed.profile_generation,
            document: app.bridge.lock().readers.document(tab),
            navigation: listed.page.navigation_seq()?,
            url: listed.url.clone(),
        })
    }

    pub async fn scan(
        &self,
        app: &AppCoordinator,
        query: &str,
        first: usize,
        limit: usize,
        expected: Option<&Page>,
        jump: Option<&Sample>,
    ) -> Option<Page> {
        let engine = app.engine()?;
        let args = json!({
            "query": query, "url": self.url, "first": first, "limit": limit,
            "expected": expected.map(|page| json!({"count": page.count, "revision": page.revision})),
            "jump": jump,
        });
        let script = format!("({SCRIPT})({args})");
        let (answer, _) =
            evaluate_in_world(engine.as_ref(), self.engine, None, WORLD, &script).await;
        let page: Page = serde_json::from_value(answer?).ok()?;
        page.valid(first, limit, expected, jump).then_some(page)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Group, PAGE_SIZE, State, clear};
    use super::*;
    use yukon_state::model::TabPage;

    #[test]
    fn selecting_the_second_result_activates_the_already_open_tab() {
        use super::super::{Tool, run};
        use futures::executor::block_on;
        use yukon_state::actions::PageUpdate;
        use yukon_state::{Action, NewTab};

        let _scope = crate::control_scope::ControlScope::isolated();
        let (app, mock) = crate::coordinator::tests::plain_app();
        let state = app.shown_state();
        let window = state.focus_order.first().unwrap();
        let profile = &state.window(window.as_str()).unwrap().profile_id;
        let url = "https://example.org/results";
        let source = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: Some(url.into()),
                    ..NewTab::default()
                },
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        let page = app.engine_tab(&source).unwrap();
        let home = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab::default(),
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        app.dispatch_action(Action::UpdatePage {
            tab: source.clone(),
            update: PageUpdate {
                loading: Some(false),
                ..PageUpdate::default()
            },
        })
        .unwrap();
        let query = r#""quoted"\[literal]"#;
        mock.set_devtools_handler("Runtime.evaluate", move |id, params| {
            let expression = params["expression"].as_str().unwrap();
            let arguments = expression.strip_prefix(&format!("({SCRIPT})(")).unwrap().strip_suffix(')').unwrap();
            let args: serde_json::Value = serde_json::from_str(arguments).unwrap();
            assert_eq!(id, page);
            assert_eq!(params["contextId"], id.get() + 1000);
            assert_eq!(args["url"], url);
            assert_eq!(args["query"], query);
            let hits = [json!({"start": 0, "excerpt": "First"}), json!({"start": 30, "excerpt": "Second"})];
            let samples = if !args["jump"].is_null() {
                assert_eq!(args["first"], 1);
                assert_eq!(args["jump"], hits[1]);
                &hits[1..]
            } else if args["limit"] == 1 {
                &hits[..1]
            } else {
                &hits[..]
            };
            Ok(json!({"result": {"value": {"count": 2, "revision": "125", "clipped": false, "samples": samples}}}))
        });
        let request =
            |action: &str| block_on(run(&app, window, profile, Tool::Find, action, query));
        let overview = request("search");
        assert_eq!(overview.rows.len(), 1, "{}", overview.message);
        let details = request(&overview.rows[0].buttons[1].action);
        assert_eq!(details.rows[1].detail, "Second");
        assert_eq!(
            app.store()
                .snapshot()
                .active_tab(window.as_str())
                .unwrap()
                .id,
            home
        );
        request(&details.rows[1].buttons[0].action);
        assert_eq!(
            app.store()
                .snapshot()
                .active_tab(window.as_str())
                .unwrap()
                .id,
            source
        );
    }

    #[test]
    fn a_reply_must_match_the_document_range_and_jump_target() {
        let original = Page {
            count: 4,
            clipped: false,
            revision: "123".to_owned(),
            samples: vec![Sample {
                start: 15,
                excerpt: "the word".to_owned(),
            }],
        };
        for changes in 0..32 {
            let mut reply = original.clone();
            if changes & 1 != 0 {
                reply.revision.push('4');
            }
            if changes & 2 != 0 {
                reply.count += 1;
            }
            if changes & 4 != 0 {
                reply.samples[0].start += 1;
            }
            if changes & 8 != 0 {
                reply.samples[0].excerpt.push('s');
            }
            if changes & 16 != 0 {
                reply.samples.clear();
            }
            assert_eq!(
                reply.valid(3, 1, Some(&original), original.samples.first()),
                changes == 0
            );
        }
        assert!(!original.valid(4, 1, None, None));
        assert!(!original.valid(0, 2, None, None));
    }

    #[test]
    fn late_replies_never_restore_a_cleared_or_replaced_query() {
        let home = WindowId::new("window");
        let other = WindowId::new("elsewhere");
        let profile = ProfileId::default_profile();
        let mut state = State::default();
        let first = state.begin(&home, &profile, "apple");
        let second = state.begin(&home, &profile, "pear");
        let independent = state.begin(&other, &profile, "apple");
        assert!(state.session(&home, &profile, first).is_none());
        assert!(state.session(&home, &profile, independent).is_none());
        assert!(
            state
                .session(&home, &ProfileId::new("other"), second)
                .is_none()
        );
        assert!(state.session(&home, &profile, second).is_some());
        clear(&mut state, |_| true);
        let fresh = state.begin(&home, &profile, "apple");
        for stale in [first, second, independent] {
            assert!(state.session(&home, &profile, stale).is_none());
            assert!(state.session(&other, &profile, stale).is_none());
        }
        assert!(state.session(&home, &profile, fresh).is_some());
    }

    #[test]
    fn actions_identify_a_specific_occurrence_across_result_pages() {
        let window = WindowId::new("window");
        let profile = ProfileId::default_profile();
        let mut state = State::default();
        let serial = state.begin(&window, &profile, "query");
        let session = state.session(&window, &profile, serial).unwrap();
        let group = Group {
            source: Source {
                tab: TabId::new("tab"),
                window,
                engine: EngineTabId::from_raw(1).unwrap(),
                profile_generation: 0,
                document: 1,
                navigation: 1,
                url: "https://example.org/".to_owned(),
            },
            title: "Page".to_owned(),
            first: PAGE_SIZE,
            page: Page {
                count: PAGE_SIZE + 2,
                clipped: false,
                revision: "test".to_owned(),
                samples: vec![
                    Sample {
                        start: 124,
                        excerpt: "first query".to_owned(),
                    },
                    Sample {
                        start: 240,
                        excerpt: "second query".to_owned(),
                    },
                ],
            },
        };
        session.groups = vec![group; PAGE_SIZE + 1];
        let overview = session.overview(0);
        assert_eq!(overview.rows.len(), PAGE_SIZE + 1);
        assert_eq!(
            overview.rows[PAGE_SIZE].buttons[0].action,
            format!("{serial}/tabs/0/{PAGE_SIZE}")
        );
        let details = session.details(PAGE_SIZE);
        assert_eq!(details.rows[1].detail, "second query");
        assert_eq!(
            details.rows[1].buttons[0].action,
            format!("{serial}/go/{PAGE_SIZE}/{}", PAGE_SIZE + 1)
        );
        assert_eq!(
            details.rows[2].buttons[0].action,
            format!("{serial}/tabs/0/{PAGE_SIZE}")
        );
    }

    #[test]
    fn browser_and_renderer_must_both_report_an_ordinary_live_tab() {
        let owner = EngineProfileId::from_raw(1).unwrap();
        let window = WindowId::new("window");
        let regular = ProfileId::default_profile();
        for mask in 0..1024 {
            let profile = if mask & 1 != 0 {
                ProfileId::incognito(&window, &regular)
            } else {
                regular.clone()
            };
            let mut tab = Tab::new(
                TabId::new("tab"),
                window.clone(),
                profile.clone(),
                "https://example.org/",
                0,
            );
            if mask & 2 != 0 {
                tab.page = TabPage::ASLEEP;
            }
            tab.live.discarded = mask & 4 != 0;
            tab.live.peek = mask & 128 != 0;
            tab.live.ghost_url = (mask & 256 != 0).then(|| tab.url.clone());
            tab.live.loading = mask & 512 != 0;
            let info = TabInfo {
                profile: if mask & 8 != 0 {
                    EngineProfileId::from_raw(2)
                } else {
                    Some(owner)
                },
                closed: mask & 16 != 0,
                discarded: mask & 32 != 0,
                frozen: mask & 64 != 0,
                ..TabInfo::default()
            };
            assert_eq!(eligible(&tab, &profile) && live(&info, owner), mask == 0);
            assert!(!eligible(&tab, &ProfileId::new("another")));
        }
    }
}
