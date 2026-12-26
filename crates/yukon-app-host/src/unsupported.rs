#[cfg(test)]
#[path = "launch.rs"]
mod launch;

use yukon_engine::engine_api::YukonEngineApi;

pub(crate) fn remember_wide_failure(_: &str) {}

pub(crate) unsafe fn start(_: *const YukonEngineApi) -> anyhow::Result<()> {
    anyhow::bail!(
        "the app library runs inside the Linux and Windows engines; macOS starts from the yukon binary"
    )
}

pub(crate) fn release() {}
