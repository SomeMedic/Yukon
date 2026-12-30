#[path = "../scripting.rs"]
mod shared;
pub use shared::*;

pub mod mac;

use crate::coordinator::AppCoordinator;
use std::sync::{Arc, OnceLock, Weak};

fn available(app: &AppCoordinator) -> bool {
    !app.curtain_active() && !app.has_private_locks()
}

fn coordinator_cell() -> &'static OnceLock<Weak<AppCoordinator>> {
    static COORDINATOR: OnceLock<Weak<AppCoordinator>> = OnceLock::new();
    &COORDINATOR
}

fn coordinator() -> Option<Arc<AppCoordinator>> {
    coordinator_cell()
        .get()
        .and_then(Weak::upgrade)
        .filter(|app| available(app))
}
