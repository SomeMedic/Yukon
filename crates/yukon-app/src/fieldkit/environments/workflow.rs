use super::*;
use futures::executor::block_on;
use yukon_state::NewTab;
use yukon_state::actions::PageUpdate;

fn action(panel: &Panel, prefix: &str) -> String {
    panel
        .rows
        .iter()
        .flat_map(|row| &row.buttons)
        .find(|button| button.action.starts_with(prefix))
        .unwrap_or_else(|| panic!("no {prefix} in {panel:?}"))
        .action
        .clone()
}

#[test]
fn same_tab_navigation_requires_a_fresh_one_shot_confirmation_from_the_live_document() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let dir = tempfile::tempdir().unwrap();
    let (app, mock) = crate::coordinator::tests::unstarted_app_with(
        "environments",
        crate::CoordinatorConfig {
            data_dir: Some(dir.path().to_owned()),
            ..Default::default()
        },
    );
    app.start();
    app.pump();
    let initial = app.shown_state();
    let window = &initial.focus_order[0];
    let profile = &initial.windows[window].profile_id;
    let open = |url: Option<&str>| {
        let id = app
            .dispatch_action(Action::NewTab {
                window: window.clone(),
                tab: NewTab {
                    url: url.map(str::to_owned),
                    ..NewTab::default()
                },
            })
            .unwrap()
            .tab
            .unwrap();
        app.reconcile();
        id
    };
    let url = "https://staging.example.test/a%2Fb/123?token=private#identity";
    let target = "https://example.test/a%2Fb/123";
    let source = open(Some(url));
    let engine_tab = app.engine_tab(&source).unwrap();
    mock.set_committed_page(engine_tab, url).unwrap();
    mock.set_page(engine_tab, url, false).unwrap();
    let home = open(None);
    app.dispatch_action(Action::UpdatePage {
        tab: source.clone(),
        update: PageUpdate {
            loading: Some(false),
            ..Default::default()
        },
    })
    .unwrap();
    let request = |command: &str, text: &str| {
        block_on(run(
            &app,
            window,
            profile,
            Tool::Environments,
            command,
            text,
        ))
    };
    let submit = |panel: Panel, text: &str| request(&panel.prompt.unwrap().submit, text);
    let mut setup = submit(request("", ""), "Northwind");
    for (slot, site) in [
        (1, "https://staging.example.test"),
        (2, "https://example.test"),
    ] {
        let bind = &setup.rows[slot + 1].buttons[0].action;
        let form = request(bind, "");
        let save = &form.prompt.unwrap().submit;
        let wrong_scheme = site.replacen("https://", "http://", 1);
        let retry = request(save, &wrong_scheme);
        assert_eq!(retry.prompt.as_ref().unwrap().value, wrong_scheme);
        let secret = request(save, "https://other.test/?token=hidden");
        assert!(secret.prompt.unwrap().value.is_empty());
        setup = submit(retry, site);
        assert!(request(save, &wrong_scheme).prompt.is_none());
    }
    let list = request(&action(&setup, "tabs:"), "");
    let inspect = action(&list, "review:");
    let preview = request(&inspect, "");
    assert!(
        preview.rows.iter().any(|row| row.detail == target),
        "{preview:?}"
    );
    assert!(!format!("{preview:?}").contains("private"));
    let pending = action(&preview, "open:");
    let ticket = || action(&request(&inspect, ""), "open:");
    let active = || {
        app.shown_state()
            .active_tab(window.as_str())
            .unwrap()
            .id
            .clone()
    };
    assert_eq!(active(), home);
    request("open:unknown", "");
    request(&pending, "");
    assert_eq!(active(), home);
    let pending = ticket();
    mock.set_committed_page(engine_tab, url).unwrap();
    request(&pending, "");
    assert_eq!(active(), home);
    let pending = ticket();
    clear(&mut app.fieldkit.environments.lock(), |id| id == profile);
    request(&pending, "");
    assert_eq!(active(), home);
    let pending = ticket();
    mock.set_page(engine_tab, "https://unexpected.test/", false)
        .unwrap();
    request(&pending, "");
    assert_eq!(active(), home);
    mock.set_page(engine_tab, url, false).unwrap();
    let pending = ticket();
    assert_eq!(app.shown_state().tabs[&source].url, url);
    request(&pending, "");
    let current = app.shown_state();
    assert_eq!(active(), source);
    assert_eq!(current.tabs[&source].page.navigation(), Some(target));
    assert!(current.tabs[&home].shows_new_tab());
    assert!(app.fieldkit.environments.lock().pending.is_empty());
}
