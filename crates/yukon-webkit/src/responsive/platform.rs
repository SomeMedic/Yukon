pub const AVAILABLE: bool = false;

pub enum Snapshot {}

impl Snapshot {
    pub fn bgra(self) -> Option<Vec<u8>> {
        match self {}
    }
}

pub async fn snapshot(_: &str, _: u32, _: u32) -> Option<Snapshot> {
    None
}
