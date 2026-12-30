use super::{Branch, Panel, observe, ordinary, unavailable};
use crate::coordinator::AppCoordinator;
use crate::webkit::tabs::{UNSAVED_DEADLINE, UNSAVED_WORK};
use futures::{StreamExt, stream};
use yukon_engine::EngineTabId;
use yukon_state::tab_use::{KeptOpen, page_in_use};
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};
use yukon_ui::Confirmation;
use yukon_ui::i18n::{t, tf};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Target {
    id: TabId,
    window: WindowId,
    generation: u64,
    url: String,
    navigation: u64,
    sleeping: bool,
    engine: Option<EngineTabId>,
    document: u64,
}

pub(super) fn targets(browser: &BrowserState, branch: &Branch) -> Option<Vec<Target>> {
    branch
        .members
        .iter()
        .map(|(id, generation)| {
            let tab = browser.tabs.get(id)?;
            if id == &branch.original
                || !ordinary(tab, &branch.profile)
                || tab.profile_generation != *generation
                || tab.pin.is_some()
                || browser.in_pinned_container(id.as_str())
                || browser.split_of(id.as_str()).is_some()
                || page_in_use(browser, tab)
                || tab.live.loading
                || tab.live.navigation.is_some()
                || !tab.live.prompts.is_empty()
            {
                return None;
            }
            Some(Target {
                id: id.clone(),
                window: tab.window_id.clone(),
                generation: *generation,
                url: tab.url.clone(),
                navigation: tab.page.nav_seq,
                sleeping: tab.live.discarded || !tab.page.has_page(),
                engine: None,
                document: 0,
            })
        })
        .collect()
}

fn plan(app: &AppCoordinator, profile: &ProfileId, id: u64) -> Option<Vec<Target>> {
    let browser = app.shown_state();
    let mut items = {
        let mut state = app.fieldkit.branch.lock();
        observe(&mut state, &browser);
        targets(&browser, state.branch(profile, id)?)?
    };
    for target in &mut items {
        target.engine = app.engine_tab(&target.id);
        target.document = app.bridge.lock().readers.document(&target.id);
    }
    Some(items)
}

async fn unedited(app: &AppCoordinator, profile: &ProfileId, target: &Target) -> bool {
    if target.sleeping {
        return true;
    }
    let browser = app.shown_state();
    let Some(tab) = browser.tabs.get(&target.id) else {
        return false;
    };
    if !ordinary(tab, profile)
        || tab.url != target.url
        || tab.profile_generation != target.generation
        || !tab.page.has_page()
        || tab.live.discarded
        || tab.page.nav_seq != target.navigation
    {
        return false;
    }
    if app.engine_tab(&target.id) != target.engine
        || app.bridge.lock().readers.document(&target.id) != target.document
    {
        return false;
    }
    if let Some(page) = target.engine {
        let Some(info) = app.engine().and_then(|engine| engine.tab_info(page).ok()) else {
            return false;
        };
        if info.asks_before_leaving
            || info.closed
            || info.discarded
            || info.frozen
            || info.profile.is_none()
            || info.profile != app.engine_profile(profile)
        {
            return false;
        }
    }
    let script = format!("post(\"result\", JSON.stringify({UNSAVED_WORK}))");
    app.evaluate_page_within(&target.id, &script, UNSAVED_DEADLINE)
        .await
        .is_some_and(|answer| answer.as_bool() == Some(false))
}

fn protected(app: &AppCoordinator, profile: &ProfileId, id: u64) -> Panel {
    let browser = app.shown_state();
    let mut guard = app.fieldkit.branch.lock();
    let Some(branch) = guard.branch(profile, id) else {
        return unavailable();
    };
    let mut panel = branch.review(&browser, id);
    panel.message = t("Nothing closed. Separate pinned, split, busy or edited tabs and retry once all pages are ready.").to_owned();
    panel
}

pub(super) async fn request(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    id: u64,
) -> Panel {
    let Some(before) = plan(app, profile, id) else {
        return protected(app, profile, id);
    };
    let browser = app.shown_state();
    let Some((home, navigation)) = browser
        .active_tab(window.as_str())
        .map(|tab| (tab.id.clone(), tab.page.nav_seq))
    else {
        return unavailable();
    };
    let name = {
        let mut state = app.fieldkit.branch.lock();
        let Some(branch) = state.branch(profile, id) else {
            return unavailable();
        };
        branch.title.clone()
    };
    let question = Confirmation {
        title: tf("End branch “{name}”?", &[("name", &name)]),
        message: tf(
            "Branch tabs to close: {count}. The temporary page list will be removed. The original tab and saved bookmarks will stay.",
            &[("count", &before.len().to_string())],
        ),
        confirm: if before.is_empty() {
            t("Forget branch")
        } else {
            t("Close branch")
        }
        .to_owned(),
        destructive: true,
    };
    if !app.ask_in_window(window, question).await.unwrap_or(false) {
        let current = app.shown_state();
        return app.fieldkit.branch.lock().overview(&current, profile);
    }
    let unchanged = || {
        let current = app.shown_state();
        current.active_tab(window.as_str()).is_some_and(|tab| {
            tab.id == home && tab.page.nav_seq == navigation && ordinary(tab, profile)
        }) && plan(app, profile, id).as_ref() == Some(&before)
    };
    if !unchanged() {
        return unavailable();
    }
    if !before.is_empty() {
        let mut checks = stream::iter(before.iter().map(|target| unedited(app, profile, target)))
            .buffer_unordered(4);
        while let Some(ok) = checks.next().await {
            if !ok {
                return protected(app, profile, id);
            }
        }
        if !unchanged() {
            return unavailable();
        }
        let tabs: Vec<_> = before.iter().map(|target| target.id.clone()).collect();
        let current = app.shown_state();
        let Some(action) = KeptOpen::of(&current).close_if_all_idle(&tabs) else {
            return protected(app, profile, id);
        };
        let affected = app.pages_closed_by(&action);
        if affected.removed != tabs || !affected.unloaded.is_empty() {
            return protected(app, profile, id);
        }
        if app.dispatch_action(action).is_err()
            || app
                .store()
                .read(|state| tabs.iter().any(|tab| state.tabs.contains_key(tab)))
        {
            return Panel::new(t(
                "Some tabs are still open. Review the branch before trying again.",
            ));
        }
    }
    let browser = app.shown_state();
    let mut guard = app.fieldkit.branch.lock();
    observe(&mut guard, &browser);
    if !guard
        .branch(profile, id)
        .is_some_and(|b| b.members.is_empty())
    {
        return unavailable();
    }
    guard.branches.remove(&id);
    if guard.branches.is_empty() {
        guard.known.clear();
    }
    let mut panel = guard.overview(&browser, profile);
    panel.message = t("Branch ended. Saved bookmarks were kept.").to_owned();
    panel
}
