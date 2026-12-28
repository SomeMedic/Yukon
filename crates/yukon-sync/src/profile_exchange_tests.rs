use serde_json::json;
use yukon_state::actions::Action;
use yukon_state::settings::SettingsPatch;
use yukon_state::sync_api::SyncState;

use super::rebase_tests::{default_profile, pin_urls, pinned_set};
use super::tests::{Mac, mac, open_win, tmp};

fn apply(m: &Mac, patch: SettingsPatch) {
    m.store
        .dispatch(Action::UpdateSettings {
            patch,
            from_sync: false,
        })
        .unwrap();
}

fn check(m: &Mac, theme: &str, scheme: &str, width: f64) {
    let state = m.store.snapshot();
    assert_eq!(m.engine.published().status.state, SyncState::Updated);
    assert_eq!(state.settings.get("browserTheme"), Some(json!(theme)));
    assert_eq!(state.settings.get("appearance"), Some(json!(scheme)));
    assert_eq!(state.settings.sidebar_width, width);
}

#[test]
fn theme_follows_the_folder_and_recovery_phrase_but_window_geometry_stays_local() {
    let (folder, a, b, c) = (tmp(), mac("River"), mac("Ridge"), mac("Bay"));
    apply(
        &a,
        SettingsPatch::new()
            .set("browserTheme", "carbon")
            .set("appearance", "dark")
            .set("sidebarWidth", 321.0),
    );
    apply(&b, SettingsPatch::new().set("sidebarWidth", 322.0));
    apply(&c, SettingsPatch::new().set("sidebarWidth", 323.0));
    let path = a.turn_on_dir(folder.path());
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    b.cycles(2);
    assert_ne!(a.dev_id(), b.dev_id());
    check(&b, "carbon", "dark", 322.0);
    assert!(b.engine.set_type_synced("settings", false));
    apply(&a, SettingsPatch::new().set("browserTheme", "canoe"));
    a.cycles(2);
    b.cycles(2);
    check(&b, "carbon", "dark", 322.0);
    assert!(b.engine.set_type_synced("settings", true));
    b.cycles(2);
    check(&b, "canoe", "dark", 322.0);
    apply(&b, SettingsPatch::new().set("appearance", "auto"));
    b.cycles(2);
    a.cycles(2);
    check(&a, "canoe", "auto", 321.0);
    c.engine.enter_phrase(&path, &a.words()).unwrap();
    c.cycles(2);
    assert_ne!(a.dev_id(), c.dev_id());
    assert_ne!(b.dev_id(), c.dev_id());
    check(&c, "canoe", "auto", 323.0);
}

#[test]
fn offline_pins_merge_and_an_unpinned_page_stays_unpinned_after_recovery() {
    let (folder, a, b, c) = (tmp(), mac("Range"), mac("Lake"), mac("Forest"));
    let profile = default_profile();
    let mail = "https://mail.example/";
    let maps = "https://maps.example/";
    let path = a.turn_on_dir(folder.path());
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    b.cycles(2);
    pin_urls(&a.store, &a.engine, &profile, &[mail]);
    pin_urls(&b.store, &b.engine, &profile, &[maps]);
    for m in [&a, &b, &a, &b] {
        m.cycles(1);
    }
    for m in [&a, &b] {
        assert_eq!(
            pinned_set(&m.store, &profile),
            [mail, maps].map(String::from).into()
        );
    }
    let before = a.store.snapshot();
    let tab = before
        .tabs
        .values()
        .find(|t| t.url == mail)
        .unwrap()
        .id
        .clone();
    a.store.dispatch(Action::SetPin { tab, pin: None }).unwrap();
    a.engine.note_pin_choices(&before, &a.store.snapshot());
    a.cycles(2);
    b.cycles(2);
    c.engine.enter_phrase(&path, &a.words()).unwrap();
    c.cycles(2);
    open_win(&c.store, &profile, None);
    c.cycles(2);
    for m in [&a, &b, &c] {
        assert_eq!(
            pinned_set(&m.store, &profile),
            [maps.to_owned()].into(),
            "{}",
            m.name
        );
    }
}
