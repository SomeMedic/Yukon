use yukon_state::{ProfileId, TabId, WindowId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportTarget {
    pub profile: ProfileId,
    pub window: WindowId,
    pub tab: TabId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportedSession {
    pub windows: usize,
    pub reused: usize,
    pub omitted: usize,
    pub resume: Option<ImportTarget>,
}
