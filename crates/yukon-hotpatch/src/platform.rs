use std::process::ExitCode;

pub(super) fn run() -> ExitCode {
    eprintln!("yukon-hotpatch: hot patching drives the macOS Yukon.app; run it on a Mac");
    ExitCode::FAILURE
}
