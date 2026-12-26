use std::process::ExitCode;

use yukon_engine_ipc::engine::run_reference_engine;

fn main() -> ExitCode {
    match run_reference_engine() {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("yukon-engine-stub: {error}");
            ExitCode::from(2)
        }
    }
}
