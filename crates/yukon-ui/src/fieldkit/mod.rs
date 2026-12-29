use yukon_state::{ProfileId, TabId, WindowId};

mod view;
pub(crate) use view::HomeTools;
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
}

impl Tool {
    const ALL: [Self; 14] = [
        Self::Timeline,
        Self::Tiles,
        Self::Radar,
        Self::Trail,
        Self::Find,
        Self::Ghost,
        Self::Snapshots,
        Self::Islands,
        Self::Stack,
        Self::Benches,
        Self::Branch,
        Self::Parking,
        Self::Scroll,
        Self::Accounts,
    ];

    fn submit(self) -> Option<&'static str> {
        match self {
            Self::Find => Some("search"),
            Self::Ghost | Self::Accounts => Some("open"),
            Self::Benches => Some("save"),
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
    pub origin: Origin,
    pub generation: u64,
    pub tool: Tool,
    pub action: String,
    pub input: String,
}

#[derive(Clone, Debug, Default)]
pub struct Home {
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
pub struct Panel {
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
    pub title: String,
    pub detail: String,
    pub buttons: Vec<Button>,
    pub depth: usize,
    pub section: bool,
    pub parked: bool,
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
    pub label: String,
    pub action: String,
}

impl Button {
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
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
        self.reset();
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
