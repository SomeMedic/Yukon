use std::sync::Arc;
use yukon_state::{BrowserState, ProfileId, TabId, WindowId};

mod view;
pub type AmbientSample = futures::channel::oneshot::Receiver<Option<([u32; 3], bool)>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Atmosphere {
    pub dynamic: bool,
    pub weather: Weather,
    pub ambient: bool,
    pub wheel: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    #[default]
    Off,
    Rain,
    Snow,
    Fog,
    Clouds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Curtain {
    Present(TabId, u64),
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockScope {
    Tab,
    Workspace,
}

pub(crate) use view::mount::ToolMount;
pub(crate) use view::shelf::shelf_overlay;
pub use view::shelf::{ShelfAction, ShelfSnapshot, ShelfValue};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Timeline,
    Tiles,
    Radar,
    Trail,
    Find,
    Ghost,
    Snapshots,
    Islands,
    Stack,
    Benches,
    Branch,
    Parking,
    Scroll,
    Accounts,
    Mixer,
    Ocr,
    Shot,
    Convert,
    Shelf,
    Notes,
    Marker,
    Cite,
    Localhost,
    Environments,
    Responsive,
    Diff,
    Json,
    Requests,
    Assets,
    Privacy,
    Permissions,
    Cleaner,
    Curtain,
    Reset,
    Lock,
    Landscapes,
    Weather,
    Ambient,
    Wheel,
    Gestures,
    Cinema,
    Spatial,
    Snooze,
    Pairs,
    Collections,
}

impl Tool {
    const GROUPS: [&[Self]; 7] = [
        &[
            Self::Timeline,
            Self::Tiles,
            Self::Radar,
            Self::Trail,
            Self::Find,
            Self::Ghost,
            Self::Snapshots,
        ],
        &[
            Self::Islands,
            Self::Stack,
            Self::Benches,
            Self::Branch,
            Self::Parking,
            Self::Scroll,
            Self::Accounts,
        ],
        &[
            Self::Mixer,
            Self::Ocr,
            Self::Shot,
            Self::Convert,
            Self::Shelf,
            Self::Notes,
            Self::Marker,
            Self::Cite,
        ],
        &[
            Self::Localhost,
            Self::Environments,
            Self::Responsive,
            Self::Diff,
            Self::Json,
            Self::Requests,
            Self::Assets,
        ],
        &[
            Self::Privacy,
            Self::Permissions,
            Self::Cleaner,
            Self::Curtain,
            Self::Reset,
            Self::Lock,
        ],
        &[
            Self::Landscapes,
            Self::Weather,
            Self::Ambient,
            Self::Wheel,
            Self::Gestures,
            Self::Cinema,
            Self::Spatial,
        ],
        &[Self::Snooze, Self::Pairs, Self::Collections],
    ];
    const COUNT: usize = Self::Collections as usize + 1;

    #[cfg(test)]
    fn all() -> impl Iterator<Item = Self> {
        Self::GROUPS.into_iter().flatten().copied()
    }

    fn submit(self) -> Option<&'static str> {
        match self {
            Self::Find | Self::Notes => Some("search"),
            Self::Ghost | Self::Accounts => Some("open"),
            Self::Benches => Some("save"),
            Self::Localhost => Some("add"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Origin {
    pub window: WindowId,
    pub profile: ProfileId,
    pub tab: TabId,
}

#[derive(Debug)]
pub struct Request {
    pub navigation: u64,
    pub origin: Origin,
    pub generation: u64,
    pub tool: Tool,
    pub action: String,
    pub input: String,
}

#[derive(Clone, Debug, Default)]
pub struct Home {
    pub compare: u64,
    pub tiles: Vec<Row>,
    pub generation: u64,
}

#[derive(Clone, Debug)]
pub struct Card {
    pub title: String,
    pub site: String,
    pub action: String,
    pub remove: String,
}

#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub text: String,
    pub save: String,
}

#[derive(Clone, Debug, Default)]
pub struct Prompt {
    pub placeholder: String,
    pub value: String,
    pub submit: String,
    pub button: String,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub title: String,
    pub detail: String,
    pub width: u32,
    pub height: u32,
    pub bgra: std::sync::Arc<[u8]>,
}

pub type CinemaSample = futures::channel::oneshot::Receiver<Option<[u16; 4]>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpatialKind {
    Tab,
    Document,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpatialItem {
    pub kind: SpatialKind,
    pub title: String,
    pub detail: String,
    pub action: String,
}

#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub spatial: Vec<SpatialItem>,
    pub video: Option<[u16; 4]>,
    pub prompt: Option<Prompt>,
    pub previews: Vec<Preview>,
    pub dismiss: bool,
    pub clear_input: bool,
    pub editor: Option<Editor>,
    pub cards: Vec<Card>,
    pub message: String,
    pub rows: Vec<Row>,
}

impl Panel {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub meter: Option<u8>,
    pub title: String,
    pub detail: String,
    pub buttons: Vec<Button>,
    pub depth: usize,
    pub section: bool,
    pub parked: bool,
    pub volume: Option<u8>,
    pub level_action: String,
}

impl Row {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            ..Self::default()
        }
    }

    pub fn button(mut self, label: impl Into<String>, action: impl Into<String>) -> Self {
        self.buttons.push(Button::new(label, action));
        self
    }

    pub fn highlight(
        mut self,
        label: impl Into<String>,
        action: impl Into<String>,
        color: usize,
    ) -> Self {
        let mut button = Button::new(label, action);
        button.swatch = Some(color);
        self.buttons.push(button);
        self
    }

    pub fn volume(mut self, level: u8, action_prefix: impl Into<String>) -> Self {
        self.volume = Some(level.min(100));
        self.level_action = action_prefix.into();
        self
    }

    pub fn section(mut self) -> Self {
        self.section = true;
        self
    }

    pub fn parked(mut self) -> Self {
        self.parked = true;
        self
    }

    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct Button {
    swatch: Option<usize>,
    pub label: String,
    pub action: String,
}

impl Button {
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            swatch: None,
            label: label.into(),
            action: action.into(),
        }
    }
}

#[derive(Default)]
struct Session {
    sequence: u64,
    selected: Option<Tool>,
    busy: bool,
    panel: Panel,
}

impl Session {
    fn begin(&mut self, tool: Tool) -> u64 {
        if matches!(
            tool,
            Tool::Mixer
                | Tool::Notes
                | Tool::Environments
                | Tool::Json
                | Tool::Requests
                | Tool::Assets
        ) && self.selected == Some(tool)
        {
            self.sequence = self.sequence.wrapping_add(1);
        } else {
            self.reset();
        }
        self.selected = Some(tool);
        self.busy = true;
        self.sequence
    }
    fn reset(&mut self) {
        self.sequence = self.sequence.wrapping_add(1);
        self.selected = None;
        self.panel = Panel::default();
        self.busy = false;
    }
    fn finish(&mut self, sequence: u64, panel: Panel) -> bool {
        if self.sequence != sequence || !self.busy {
            return false;
        }
        self.busy = false;
        self.panel = panel;
        true
    }
}

pub trait WindowTools {
    fn atmosphere(&self, _profile: &ProfileId) -> crate::fieldkit::Atmosphere {
        Default::default()
    }

    fn cinema_video(&self, _origin: Origin, _navigation: u64) -> CinemaSample {
        futures::channel::oneshot::channel().1
    }

    fn landscape_minute(&self) -> Option<u16> {
        None
    }

    fn sample_ambient(
        &self,
        _origin: crate::fieldkit::Origin,
        _navigation: u64,
    ) -> crate::fieldkit::AmbientSample {
        futures::channel::oneshot::channel().1
    }

    fn curtain(&self, _window: &WindowId) -> Option<crate::fieldkit::Curtain> {
        None
    }

    fn end_curtain(&self) {}

    fn private_lock(&self, _window: &WindowId) -> Option<crate::fieldkit::LockScope> {
        None
    }

    fn protect_tab_details(&self, state: Arc<BrowserState>) -> Arc<BrowserState> {
        state
    }

    fn private_tab_locked(&self, _tab: &TabId) -> bool {
        false
    }

    fn unlock_private(&self, _window: &WindowId) -> futures::channel::oneshot::Receiver<bool> {
        futures::channel::oneshot::channel().1
    }
}
