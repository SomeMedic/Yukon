use super::{Chrome, MenuTarget, menu_items};

#[derive(Clone, PartialEq)]
pub(super) enum SyncInput {
    SendTargets(Vec<crate::sync_api::SendTarget>),
    RemoteTabs(Vec<crate::sync_api::RemoteTabs>),
}

pub(super) fn sync_input(c: &Chrome, target: &MenuTarget) -> Option<SyncInput> {
    match target {
        MenuTarget::Tab(tab) => {
            let profile = c.state.tab(tab.as_str())?.profile_id.clone();
            Some(SyncInput::SendTargets(
                c.host
                    .sync_status()
                    .engine
                    .send_targets
                    .get(&profile)
                    .cloned()
                    .unwrap_or_default(),
            ))
        }
        MenuTarget::SidebarOverflow | MenuTarget::StripOverflow => Some(SyncInput::RemoteTabs(
            c.host
                .sync_status()
                .engine
                .remote_tabs
                .get(&c.window.profile_id)
                .cloned()
                .unwrap_or_default(),
        )),
        _ => None,
    }
}

pub(super) fn shared_folder_menu(
    c: &Chrome,
    state: &yukon_state::BrowserState,
    group: &yukon_state::GroupId,
) -> menu_items::SharedFolderMenu {
    let Some(g) = state.group(group.as_str()) else {
        return menu_items::SharedFolderMenu::Unavailable;
    };
    if !yukon_state::platform::PlatformProfile::current()
        .capabilities
        .shared_folder_menus()
        || !g.pinned
        || g.parent_id.is_some()
        || g.profile_id.is_incognito()
    {
        return menu_items::SharedFolderMenu::Unavailable;
    }
    let status = c.host.sync_status();
    match status
        .shared_folders
        .iter()
        .find(|f| f.profile_id == g.profile_id && f.group_key == g.pin_key())
    {
        Some(folder) => menu_items::SharedFolderMenu::Shared {
            status: if folder.status_text.is_empty() {
                "Syncing…".to_owned()
            } else {
                folder.status_text.clone()
            },
        },
        None => menu_items::SharedFolderMenu::Share,
    }
}
