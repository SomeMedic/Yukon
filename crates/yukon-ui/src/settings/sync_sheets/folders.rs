use super::PhraseChange;
use crate::host_data::folder_label_on;
use crate::i18n::{self, tf};
use crate::platform_copy::{COMPUTER, PLATFORM, Platform};
use crate::sync_api::FolderInfo;

pub const CLOUD_DRIVE: &str = "iCloud Drive";
pub const TURN_ON_CLOUD_DRIVE: &str = "Turn on iCloud Drive in System Settings";

pub fn no_icloud(info: Option<&FolderInfo>) -> bool {
    no_icloud_on(PLATFORM, info)
}

pub fn no_icloud_on(platform: Platform, info: Option<&FolderInfo>) -> bool {
    platform.is_mac()
        && info.is_some_and(|info| info.path == info.default_path && !info.icloud_available)
}

pub fn cloud_drive_off_on(platform: Platform, info: Option<&FolderInfo>) -> bool {
    platform.is_mac() && info.is_some_and(|i| i.in_icloud && !i.icloud_available)
}

pub fn needs_folder(info: Option<&FolderInfo>) -> bool {
    needs_folder_on(PLATFORM, info)
}

pub fn needs_folder_on(platform: Platform, info: Option<&FolderInfo>) -> bool {
    info.is_none_or(|info| {
        crate::sync_api::chosen_folder(platform, Some(info.path.clone()), |_| info.has_sync_data)
            .is_none()
    })
}

pub fn phrase_folder_ready(change: PhraseChange, info: Option<&FolderInfo>) -> bool {
    phrase_folder_ready_on(PLATFORM, change, info)
}

pub fn phrase_folder_ready_on(
    platform: Platform,
    change: PhraseChange,
    info: Option<&FolderInfo>,
) -> bool {
    info.is_some_and(|info| match change {
        PhraseChange::None => !info.path.trim().is_empty(),
        PhraseChange::PickThenEnter | PhraseChange::ChooseThenReenter => {
            !needs_folder_on(platform, Some(info))
        }
    })
}

pub fn offers_folder_prompt(platform: Platform, info: Option<&FolderInfo>) -> bool {
    !platform.is_mac() && needs_folder_on(platform, info)
}

pub const NO_FOLDER_LABEL: &str = "No sync folder chosen";

pub const NO_SAVED_FOLDER_LABEL: &str = "No saved sync folder. Stop syncing, then set it up again.";

pub fn phrase_folder_placeholder(change: PhraseChange) -> &'static str {
    match change {
        PhraseChange::None => NO_SAVED_FOLDER_LABEL,
        PhraseChange::PickThenEnter | PhraseChange::ChooseThenReenter => NO_FOLDER_LABEL,
    }
}

pub fn locked_phrase_folder(info: Option<FolderInfo>, saved: Option<String>) -> Option<FolderInfo> {
    let saved = saved.filter(|path| !path.trim().is_empty())?;
    Some(
        info.filter(|info| info.path == saved)
            .unwrap_or_else(|| FolderInfo {
                path: saved,
                ..FolderInfo::default()
            }),
    )
}

pub const CHOOSE_FOLDER_TITLE: &str = "Choose a sync folder";

pub fn choose_folder_detail(platform: Platform) -> String {
    tf(
        "Pick any folder that syncs across your devices, {examples}.",
        &[(
            "examples",
            i18n::tr(crate::platform_copy::synced_folder_examples(platform)),
        )],
    )
}

pub struct CloudDriveOffCopy {
    pub title: String,
    pub detail: String,
    pub button: &'static str,
}

pub fn cloud_drive_off_copy() -> CloudDriveOffCopy {
    CloudDriveOffCopy {
        title: tf(
            "{drive} is off on this {device}",
            &[("drive", CLOUD_DRIVE), ("device", COMPUTER)],
        ),
        detail: tf(
            "{instruction}, or pick any folder that syncs, like Dropbox.",
            &[("instruction", i18n::t(TURN_ON_CLOUD_DRIVE))],
        ),
        button: "Open iCloud Settings",
    }
}

pub fn home() -> Option<String> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .filter(|path| !path.is_empty())
}

pub fn label_of(info: &FolderInfo) -> String {
    label_of_on(PLATFORM, info)
}

pub fn label_of_on(platform: Platform, info: &FolderInfo) -> String {
    if crate::sync_api::google_drive_account(&info.path).is_some() {
        "Google Drive".into()
    } else {
        folder_label_on(platform, &info.path, home().as_deref())
    }
}

pub fn saved_label(path: &str) -> String {
    if let Some(rest) = path
        .strip_prefix("/Users/")
        .and_then(|r| r.find('/').map(|i| &r[i..]))
    {
        return format!("~{rest}");
    }
    folder_label_on(PLATFORM, path, home().as_deref())
}
