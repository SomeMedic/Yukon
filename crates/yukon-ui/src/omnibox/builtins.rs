use std::sync::Arc;

use yukon_state::commands::{COMMANDS, Command};
use yukon_state::omnibox::bar_keywords::keyword_strings;
use yukon_state::omnibox::suggest::{CommandAction, PreparedAction};

fn needs_a_window(command: Command) -> bool {
    matches!(
        command,
        Command::CloseDuplicateTabs | Command::SortTabs | Command::ToggleMute | Command::TidyPins
    )
}

pub(super) fn prepare_builtin(mut action: CommandAction) -> Arc<PreparedAction> {
    if let Some(localized) = crate::i18n::lookup(crate::i18n::active(), &action.title) {
        let english = std::mem::replace(&mut action.title, localized.to_owned());
        action.keywords.push(english);
    }
    PreparedAction::new(action)
}

pub(super) fn base_actions(
    platform: crate::platform::Platform,
    incognito: bool,
) -> Vec<CommandAction> {
    COMMANDS
        .iter()
        .filter(|spec| !spec.command.id().starts_with("std:"))
        .filter(|spec| spec.offered_on(platform) && !needs_a_window(spec.command))
        .filter(|spec| {
            !incognito
                || !matches!(
                    spec.command,
                    Command::ToggleAdaptiveDarkModeForSite | Command::TogglePinnedRow
                )
        })
        .filter(|spec| spec.variants.is_empty() || spec.chooses.is_some())
        .flat_map(|spec| {
            let base = spec.command.id();
            let mut rows = Vec::new();
            if spec.chooses.is_some() {
                for variant in spec.variants {
                    let id = format!("{base}:{}", variant.arg);
                    let mut keywords = vec![spec.title.to_lowercase()];
                    if let Some(localized) = crate::i18n::lookup(crate::i18n::active(), spec.title)
                    {
                        keywords.push(localized.to_owned());
                    }
                    keywords.extend(keyword_strings(&id));
                    rows.push(CommandAction {
                        title: spec.command_bar_title(Some(variant.arg)),
                        hint: None,
                        icon: variant.symbol.or(spec.symbol).map(str::to_owned),
                        id,
                        keywords,
                    });
                }
            } else {
                rows.push(CommandAction {
                    id: base.to_owned(),
                    title: spec.command_bar_title(None),
                    keywords: keyword_strings(base),
                    hint: None,
                    icon: spec.symbol.map(str::to_owned),
                });
            }
            rows
        })
        .collect()
}
