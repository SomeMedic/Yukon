use serde::{Deserialize, Serialize};
use yukon_state::model::{Frame, TabLayout};
use yukon_state::saved_layout::SavedLayout;

use super::codec;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Window {
    pub frame: Option<Frame>,
    pub maximized: bool,
    pub restored_frame: Option<Frame>,
    pub tab_layout: TabLayout,
    #[serde(with = "codec")]
    pub layout: SavedLayout,
}

pub(super) fn valid_frame(frame: Frame) -> bool {
    frame.is_valid()
        && frame.width <= 65_536.0
        && frame.height <= 65_536.0
        && frame.x.abs() <= 262_144.0
        && frame.y.abs() <= 262_144.0
}
