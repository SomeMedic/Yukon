use yukon_state::DataDir;
use yukon_state::launch_rescue::GuardNote;

pub(crate) fn note(_: &DataDir) -> Option<GuardNote> {
    None
}
