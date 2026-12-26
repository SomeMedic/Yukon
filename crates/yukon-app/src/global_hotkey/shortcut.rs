use crate::coordinator::AppCoordinator;
use crate::global_hotkey::search::HotKeyRole;

impl AppCoordinator {
    pub(crate) fn open_little_yukon_from_shortcut(&self, activation: Option<String>) {
        yukon_telemetry::counts::count("little_yukon_global_shortcut_opens");
        self.summon_little_yukon(None, "little_yukon_global_shortcut_behind", activation);
    }

    pub(crate) fn toggle_little_search_from_shortcut(&self, activation: Option<String>) {
        yukon_telemetry::counts::count("little_yukon_search_shortcut_presses");
        self.toggle_little_search(activation);
    }

    pub(crate) fn global_shortcut_pressed(&self, role: HotKeyRole, activation: Option<String>) {
        match role {
            HotKeyRole::Little => {
                log::info!("the Little Yukon shortcut was pressed in another app");
                self.open_little_yukon_from_shortcut(activation);
            }
            HotKeyRole::Search => {
                log::info!("the Search with Little Yukon shortcut was pressed");
                self.toggle_little_search_from_shortcut(activation);
            }
        }
    }
}
