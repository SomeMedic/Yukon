use super::*;
use std::sync::Arc;
use yukon_state::ContainerId;
use yukon_state::windows::BrowserWindow;

fn window() -> WindowId {
    WindowId::new("first")
}

fn tab(key: &str, url: &str, opener: Option<&str>) -> Tab {
    let mut tab = Tab::new(
        TabId::new(key),
        window(),
        ProfileId::default_profile(),
        url,
        1,
    );
    tab.link_opener_id = opener.map(TabId::new);
    tab
}

fn browser(tabs: Vec<Tab>) -> BrowserState {
    let mut browser = BrowserState::default();
    for tab in tabs {
        let windows = Arc::make_mut(&mut browser.windows);
        let owner = windows.entry(tab.window_id.clone()).or_insert_with(|| {
            Arc::make_mut(&mut browser.window_order).push(tab.window_id.clone());
            Arc::new(BrowserWindow::new(
                tab.window_id.clone(),
                WindowKind::Main,
                tab.profile_id.clone(),
                0,
            ))
        });
        Arc::make_mut(owner).tab_ids.push(tab.id.clone());
        Arc::make_mut(&mut browser.tabs).insert(tab.id.clone(), Arc::new(tab));
    }
    browser
}

fn plan<'a>(state: &State, browser: &'a BrowserState) -> Plan<'a> {
    state.plan(
        browser,
        &window(),
        &ProfileId::default_profile(),
        &HashMap::new(),
    )
}

fn groups<'a>(plan: &Plan<'a>) -> Vec<Vec<&'a str>> {
    plan.islands
        .iter()
        .map(|island| {
            island
                .members
                .iter()
                .map(|&i| plan.pages[i].tab.id.as_str())
                .collect()
        })
        .collect()
}

#[test]
fn site_and_tab_chains_connect_across_visible_windows_without_matching_similar_names() {
    let mut last = tab("d", "https://reference.example/", Some("c"));
    last.window_id = WindowId::new("second");
    let b = browser(vec![
        tab("a", "https://news.sample.co.uk/one", None),
        tab("b", "https://docs.sample.co.uk/two", None),
        tab("c", "https://other.example/", Some("b")),
        tab("e", "https://sample.org/", None),
        last,
    ]);
    let domains = HashMap::from([
        ("news.sample.co.uk".into(), "sample.co.uk".into()),
        ("docs.sample.co.uk".into(), "sample.co.uk".into()),
    ]);
    let state = State::default();
    let profile = ProfileId::default_profile();
    let linked = state.plan(&b, &window(), &profile, &domains);
    assert_eq!(groups(&linked), [vec!["a", "b", "c", "d"], vec!["e"]]);
    let fallback = plan(&state, &b);
    assert_eq!(
        groups(&fallback),
        [vec!["b", "c", "d"], vec!["a"], vec!["e"]]
    );
}

#[test]
fn detaching_the_bridge_breaks_both_links_until_explicit_restore() {
    let mut state = State::default();
    let mut b = browser(vec![
        tab("a", "https://www.sample.com/one", None),
        tab("b", "https://sample.com/two", None),
        tab("c", "https://other.example/", Some("b")),
        tab("d", "https://docs.example/", Some("c")),
    ]);
    let all = plan(&state, &b);
    assert_eq!(groups(&all), [vec!["a", "b", "c", "d"]]);
    let old = all.pages[1].token;
    state.apply(&all, "detach", old).unwrap();
    let split = plan(&state, &b);
    assert_eq!(groups(&split), [vec!["c", "d"], vec!["a"], vec!["b"]]);
    assert!(state.apply(&split, "restore", old).is_none());
    Arc::make_mut(Arc::make_mut(&mut b.tabs).get_mut("b").unwrap()).url =
        "https://sample.com/updated".into();
    state.prune(&b);
    let updated = plan(&state, &b);
    assert_eq!(groups(&updated), [vec!["c", "d"], vec!["a"], vec!["b"]]);
    state
        .apply(&updated, "restore", updated.pages[1].token)
        .unwrap();
    assert_eq!(groups(&plan(&state, &b)), [vec!["a", "b", "c", "d"]]);
}

#[test]
fn splitting_a_changed_island_is_rejected_and_whole_island_splits_are_sticky() {
    let mut state = State::default();
    let old = browser(vec![
        tab("a", "https://a.com/", None),
        tab("b", "https://a.com/b", None),
    ]);
    let old_plan = plan(&state, &old);
    let stale = old_plan.islands[0].token;
    let solo = browser(vec![tab("a", "https://a.com/", None)]);
    assert!(
        state
            .apply(&plan(&state, &solo), "detach", old_plan.pages[0].token)
            .is_none()
    );
    let now = browser(vec![
        tab("a", "https://a.com/", None),
        tab("b", "https://a.com/b", None),
        tab("c", "https://b.com/", Some("b")),
    ]);
    let joined = plan(&state, &now);
    assert!(state.apply(&joined, "split", stale).is_none());
    assert!(state.separate.is_empty());
    state
        .apply(&joined, "split", joined.islands[0].token)
        .unwrap();
    let next = plan(&state, &now);
    assert_eq!(groups(&next), [vec!["a"], vec!["b"], vec!["c"]]);
    assert!(next.pages.iter().all(|p| p.separate));
    state.apply(&next, "restore", next.pages[0].token).unwrap();
    assert_eq!(plan(&state, &now).islands.len(), 3);
}

#[test]
fn private_closed_hidden_unsafe_and_other_profile_tabs_do_not_connect() {
    let mut ghost = tab("ghost", "https://a.test/ghost", Some("a"));
    ghost.live.ghost_url = Some(ghost.url.clone());
    let mut private = tab("private", "https://a.test/private", Some("a"));
    private.profile_id = ProfileId::incognito(&window(), &private.profile_id);
    let mut peek = tab("peek", "https://a.test/peek", Some("a"));
    peek.live.peek = true;
    let mut other = tab("other", "https://a.test/other", Some("a"));
    other.profile_id = ProfileId::new("work");
    let mut container = tab("container", "https://a.test/container", Some("a"));
    container.container_id = Some(ContainerId::new("work"));
    let mut hidden = tab("hidden", "https://a.test/hidden", Some("a"));
    hidden.window_id = WindowId::new("held");
    let mut b = browser(vec![
        tab("a", "https://a.test/", None),
        ghost,
        private,
        peek,
        other,
        container,
        hidden,
        tab("unsafe", "https://person:pass@a.test/", None),
        tab("local", "file:///private", None),
    ]);
    Arc::make_mut(&mut b.windows).shift_remove("held");
    let state = State::default();
    let current = plan(&state, &b);
    assert_eq!(groups(&current), [vec!["a"], vec!["container"]]);
    assert!(
        state
            .plan(&b, &window(), &ProfileId::new("work"), &HashMap::new())
            .pages
            .is_empty()
    );
}

#[test]
fn exclusions_expire_with_their_tab_or_profile_and_survive_unrelated_clears() {
    let mut state = State::default();
    let mut a = tab("a", "https://a.test/", None);
    let mut b = tab("b", "https://b.test/", None);
    b.profile_id = ProfileId::new("other");
    state.detach(&a);
    state.detach(&b);
    clear(&mut state, |profile| profile == &b.profile_id);
    assert_eq!(state.separate.len(), 1);
    assert!(state.separate.contains_key(&a.id));
    a.profile_generation += 1;
    state.prune(&browser(vec![a]));
    assert!(state.separate.is_empty());
    state.detach(&b);
    state.prune(&BrowserState::default());
    assert!(state.separate.is_empty());
}

#[test]
fn every_member_is_reachable_across_page_boundaries() {
    let b = browser(
        (0..51)
            .map(|i| tab(&i.to_string(), &format!("https://sample.test/{i}"), None))
            .collect(),
    );
    let state = State::default();
    let all = plan(&state, &b);
    let mut actions = Vec::new();
    for offset in [0, 24, 48] {
        let page = all.panel(&window(), offset);
        assert_eq!(page.rows[0].depth, 0);
        actions.extend(
            page.rows
                .into_iter()
                .filter(|r| r.depth == 1)
                .map(|r| r.buttons[0].action.clone()),
        );
    }
    assert_eq!(actions.len(), 51);
    actions.sort();
    actions.dedup();
    assert_eq!(actions.len(), 51);
}

#[test]
fn all_three_tab_graphs_match_transitive_closure_even_for_cycles_and_exclusions() {
    for mut bits in 0..4096 {
        let mut tabs = Vec::new();
        let mut separate = [false; 3];
        for (i, detached) in separate.iter_mut().enumerate() {
            let opener = bits & 3;
            let url = if bits & 4 == 0 {
                "https://a.test/"
            } else {
                "https://b.test/"
            };
            let mut page = tab(&i.to_string(), url, None);
            page.link_opener_id = (opener != 3).then(|| TabId::new(opener.to_string()));
            *detached = bits & 8 != 0;
            tabs.push(page);
            bits >>= 4;
        }
        let pages: Vec<_> = tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| Page {
                tab,
                site: host_of(&tab.url),
                token: i as u64,
                separate: separate[i],
            })
            .collect();
        let mut paths = [[false; 3]; 3];
        for (i, a) in tabs.iter().enumerate() {
            for (j, b) in tabs.iter().enumerate() {
                paths[i][j] = i == j
                    || !separate[i]
                        && !separate[j]
                        && (a.url == b.url
                            || a.link_opener_id.as_ref() == Some(&b.id)
                            || b.link_opener_id.as_ref() == Some(&a.id));
            }
        }
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    paths[i][j] |= paths[i][k] && paths[k][j];
                }
            }
        }
        let mut actual = [[false; 3]; 3];
        for set in components(&pages) {
            for &i in &set {
                for &j in &set {
                    actual[i][j] = true;
                }
            }
        }
        assert_eq!(actual, paths);
    }
}

#[test]
fn detaching_from_a_long_island_reveals_the_member_and_its_restore_action() {
    let b = browser(
        (0..30)
            .map(|i| tab(&i.to_string(), &format!("https://sample.test/{i}"), None))
            .collect(),
    );
    let mut state = State::default();
    let current = plan(&state, &b);
    let index = state
        .apply(&current, "detach", current.pages[0].token)
        .unwrap();
    let updated = plan(&state, &b);
    let panel = updated.reveal(&window(), index);
    let action = format!("restore:{}", updated.pages[index].token);
    assert!(
        panel
            .rows
            .iter()
            .any(|r| r.buttons.iter().any(|button| button.action == action))
    );
}
