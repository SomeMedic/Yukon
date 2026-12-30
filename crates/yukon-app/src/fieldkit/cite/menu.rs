use yukon_engine::{ContextMenuItem, EngineTabId};
use yukon_state::Action;
use yukon_state::windows::ToastKind;
use yukon_ui::i18n::t;
use yukon_ui::popovers::toast::toast;

use super::{Format, Source, changed, copied, format};
use crate::coordinator::AppCoordinator;

const PREFIX: &str = "yukon.cite:";

fn visible(app: &AppCoordinator, tab: EngineTabId) -> Option<Source> {
    let state = app.shown_state();
    let id = app.state_tab(tab)?;
    let source = Source::new(app, &state, state.tab(id.as_str())?)?;
    let active = state.active_tab(source.window.as_str())?;
    if source.engine != tab
        || state.focus_order.first() != Some(&source.window)
        || (active.id != id && !state.split_of(active.id.as_str())?.tab_ids().contains(&id))
    {
        return None;
    }
    Some(source)
}

impl AppCoordinator {
    pub(crate) fn cite_menu_items(&self, tab: EngineTabId, text: &str) -> Vec<ContextMenuItem> {
        let Some(text) = format::selection(text) else {
            return Vec::new();
        };
        let Some(source) = visible(self, tab) else {
            return Vec::new();
        };
        let key = source.digest(self, &text);
        [
            ("plain", t("Copy with source")),
            ("md", t("Copy as Markdown quote")),
        ]
        .into_iter()
        .map(|(mode, title)| ContextMenuItem {
            id: format!("{PREFIX}{mode}:{key}"),
            title: title.to_owned(),
            replaces: None,
        })
        .collect()
    }

    pub(crate) fn cite_menu_command(&self, tab: EngineTabId, item: &str, text: &str) -> bool {
        let Some(command) = item.strip_prefix(PREFIX) else {
            return false;
        };
        let Some((mode, key)) = command.split_once(':') else {
            return true;
        };
        let mode = match mode {
            "plain" => Format::Plain,
            "md" => Format::Markdown,
            _ => return true,
        };
        let Some(source) = visible(self, tab) else {
            return true;
        };
        let Some(expected) = format::selection(text) else {
            return true;
        };
        if key.parse::<u64>().ok() != Some(source.digest(self, &expected)) {
            return true;
        }
        let weak = self.weak();
        self.spawn(async move {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let result = source.read(&app).await;
            if visible(&app, tab).is_none_or(|now| now.token != source.token) {
                return;
            }
            let message = match result {
                Ok(text) if text == expected => {
                    source.copy(&app, mode, &text);
                    copied()
                }
                Ok(_) => changed(),
                Err(error) => error,
            };
            let toast = toast(message, ToastKind::Info, None, yukon_state::store::now_ms());
            app.dispatch_quietly(Action::PushToast {
                window: source.window,
                toast,
            });
        });
        true
    }
}
