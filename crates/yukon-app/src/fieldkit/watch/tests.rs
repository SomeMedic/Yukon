use super::*;
use serde_json::json;

fn sample(text: &str) -> Sample {
    Sample::parse(
        &json!({
            "text": text,
            "parts": [{
                "root": "price", "path": [0], "tag": "span", "image": false,
                "start": 0, "tail": 0
            }]
        })
        .to_string(),
    )
    .unwrap()
}

#[test]
fn updates_are_private_to_their_profile_and_only_radar_notifies() {
    let home = ProfileId::new("home");
    let work = ProfileId::new("work");
    for tool in [Tool::Radar, Tool::Tiles] {
        let mut state = State::default();
        state.save(tool, Source::fixture(&home, 1), sample("100"));
        state.save(tool, Source::fixture(&work, 2), sample("200"));
        let mut last = "100";
        for value in [
            None,
            Some("100"),
            Some("105"),
            None,
            Some("105"),
            Some("100"),
        ] {
            let notice = state.refresh(0, 1, value.map(sample));
            assert_eq!(state.entries[0].stale, value.is_none());
            let changed = value.is_some_and(|text| text != last);
            assert_eq!(notice.is_some(), tool == Tool::Radar && changed);
            if let Some((profile, message)) = notice {
                assert_eq!(profile, home);
                assert!(message.contains("example.org"));
                assert!(!message.contains("private-query"));
            }
            last = value.unwrap_or(last);
            assert_eq!(state.entries[0].sample.text, last);
            assert_eq!(state.entries[1].sample.text, "200");
            if tool == Tool::Tiles {
                assert_eq!(tiles(&state, &home)[0].detail, last);
                assert_eq!(tiles(&state, &work)[0].detail, "200");
            } else {
                assert!(tiles(&state, &home).is_empty());
            }
        }
    }
}

#[test]
fn clearing_one_profile_preserves_other_profiles_and_invalidates_stale_ticks() {
    let home = ProfileId::new("home");
    let work = ProfileId::new("work");
    let mut state = State::default();
    for (index, profile) in [&home, &work].into_iter().enumerate() {
        state.save(
            Tool::Tiles,
            Source::fixture(profile, index as u64 + 1),
            sample("kept"),
        );
    }
    let old = state.round;
    clear(&mut state, |profile| profile == &home);
    assert!(tiles(&state, &home).is_empty());
    assert!(state.refresh(old, 2, Some(sample("late"))).is_none());
    assert_eq!(tiles(&state, &work)[0].detail, "kept");
    state.refresh(state.round, 2, Some(sample("current")));
    assert_eq!(tiles(&state, &work)[0].detail, "current");
}

#[test]
fn removal_and_clearing_discard_late_observations() {
    let home = ProfileId::new("home");
    let mut state = State::default();
    for tool in [Tool::Radar, Tool::Tiles] {
        state.save(tool, Source::fixture(&home, 1), sample("before"));
    }
    state.remove(&ProfileId::new("work"), Tool::Radar, 1);
    state.remove(&home, Tool::Tiles, 1);
    assert_eq!(state.entries.len(), 2);
    state.remove(&home, Tool::Radar, 1);
    assert!(state.refresh(0, 1, Some(sample("late"))).is_none());
    assert_eq!(state.entries.len(), 1);
    clear(&mut state, |_| true);
    assert!(!active(&state));
    assert!(state.refresh(0, 2, Some(sample("late"))).is_none());
    assert!(state.entries.is_empty());
    state.save(Tool::Radar, Source::fixture(&home, 1), sample("fresh"));
    assert!(active(&state));
    assert!(state.refresh(0, 3, Some(sample("late"))).is_none());
    assert_eq!(state.entries[0].sample.text, "fresh");
}

#[test]
fn duplicate_pins_replace_their_baseline_and_capacity_never_evicts_a_watch() {
    let mut state = State::default();
    let profile = ProfileId::default_profile();
    for i in 1..=(PER_TOOL + 1) {
        state.save(
            Tool::Tiles,
            Source::fixture(&profile, i as u64),
            sample("100"),
        );
    }
    assert_eq!(state.entries.len(), PER_TOOL);
    assert_eq!(state.entries[0].id, 1);
    state.save(Tool::Tiles, Source::fixture(&profile, 1), sample("new"));
    assert_eq!(state.entries.len(), PER_TOOL);
    let rows = tiles(&state, &profile);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].detail, "new");
    assert!(state.refresh(0, 1, Some(sample("old"))).is_none());
    assert_eq!(tiles(&state, &profile)[0].detail, "new");
}

#[test]
fn page_replies_reject_oversized_and_untrusted_values() {
    let mut raw = json!({
        "text": "₽ 200",
        "parts": [{"root": "price", "path": [0], "tag": "span", "image": false, "start": 0, "tail": 0}]
    });
    assert!(Sample::parse(&raw.to_string()).is_some());
    for invalid in [
        "",
        "  ",
        "\u{202e}spoof",
        "\nline",
        &"x".repeat(513),
        &"🍁".repeat(257),
    ] {
        raw["text"] = json!(invalid);
        assert!(Sample::parse(&raw.to_string()).is_none());
    }
    raw["text"] = json!("price");
    for path in [vec![0; 49], vec![4096], vec![-1]] {
        raw["parts"][0]["path"] = json!(path);
        assert!(Sample::parse(&raw.to_string()).is_none());
    }
    raw["parts"] = json!([]);
    assert!(Sample::parse(&raw.to_string()).is_none());
    assert!(Sample::parse(&"x".repeat(16_385)).is_none());
}
