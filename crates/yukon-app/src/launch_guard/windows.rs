use yukon_state::DataDir;
use yukon_state::launch_rescue::GuardNote;
use yukon_state::persistence::Limits;

const FACTS: &str = "launch-guard.json";

pub(crate) fn note(dir: &DataDir) -> Option<GuardNote> {
    let facts = dir.read_json(FACTS, Limits::DOCUMENT).ok()??;
    GuardNote::from_facts(&facts)
}

#[cfg(test)]
mod tests;
