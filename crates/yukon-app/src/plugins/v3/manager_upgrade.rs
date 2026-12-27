use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::super::grants::GRANTS_FOLDER;
use super::Manager;

pub const UPGRADE_FILE: &str = "browser-upgrade.json";
pub const MAX_UPGRADE_BYTES: u64 = 4 * 1024;
pub const PLUGINS_CURRENT: &str = "plugin_v3_plugins_current_after_browser_update";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpgradeMarker {
    pub plugins_current_for: String,
    pub command_line_turned_on_once: bool,
}

pub fn marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join(GRANTS_FOLDER).join(UPGRADE_FILE)
}

pub fn read_marker(data_dir: &Path) -> UpgradeMarker {
    let path = marker_path(data_dir);
    crate::plugins::folders::read_regular_capped(&path, MAX_UPGRADE_BYTES)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| UpgradeMarker {
            command_line_turned_on_once: may_exist(&path) || has_backup(&path),
            ..Default::default()
        })
}

pub fn write_marker(data_dir: &Path, marker: &UpgradeMarker) -> Result<(), String> {
    let path = marker_path(data_dir);
    let save = |bytes: &[u8]| {
        yukon_fs::durable::replace(
            &path,
            bytes,
            yukon_fs::durable::Options::keeping_backup(crate::state_files::json_object),
        )
    };
    serde_json::to_vec_pretty(marker)
        .map_err(std::io::Error::other)
        .and_then(|bytes| {
            save(&bytes)?;
            if !has_backup(&path)
                && let Err(error) = save(&bytes)
            {
                log::warn!(target: "yukon_app::plugins::v3", "the plugin update record has no backup until the next launch: {error}");
            }
            Ok(())
        })
        .map_err(|error| format!("Yukon couldn't record its plugin update progress ({error})"))
}

fn has_backup(path: &Path) -> bool {
    yukon_fs::durable::backup_path(path).is_some_and(|backup| may_exist(&backup))
}

fn may_exist(path: &Path) -> bool {
    !std::fs::symlink_metadata(path)
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

impl Manager {
    pub fn update_plugins_for_browser(
        self: &Arc<Self>,
        version: &str,
    ) -> BTreeMap<String, Result<(), String>> {
        let before = read_marker(&self.config.data_dir);
        let mut marker = before.clone();
        let reachable = self.official_transport.lock().is_some();
        let outcomes = self.update_officials_at_start();
        if !self.closing() && !self.refuses_in_safe_mode() {
            marker.command_line_turned_on_once = true;
        }
        let current = reachable
            && !self.closing()
            && outcomes.values().all(Result::is_ok)
            && self.official_updates_due().is_empty()
            && self.legacy_upgrades_due().is_empty();
        if current && marker.plugins_current_for != version {
            yukon_telemetry::counts::count(PLUGINS_CURRENT);
            log::info!(target: "yukon_app::plugins::v3", "installed plugins are current for Yukon {version}");
            marker.plugins_current_for = version.to_owned();
        }
        if (marker != before || !has_backup(&marker_path(&self.config.data_dir)))
            && let Err(problem) = write_marker(&self.config.data_dir, &marker)
        {
            log::warn!(target: "yukon_app::plugins::v3", "{problem}");
        }
        self.env.changed();
        outcomes
    }
}
