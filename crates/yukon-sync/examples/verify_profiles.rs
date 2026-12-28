use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use yukon_state::ids::IdGen;
use yukon_state::persistence::session::{LoadOptions, SessionData};
use yukon_state::sync_api::SyncState;
use yukon_state::{BrowserState, BrowserStore};
use yukon_sync::keys::FileKeyStore;
use yukon_sync::vault::PlainFolders;
use yukon_sync::{SyncEngine, this_device_details};
use zeroize::Zeroizing;

fn profile(root: &Path, name: &str) -> Arc<SyncEngine> {
    let data = root.join(name);
    std::fs::create_dir(&data).unwrap();
    let session = SessionData::fresh(LoadOptions::default());
    let state = BrowserState::from_session(session, yukon_state::store::now_ms());
    let engine = SyncEngine::with_parts(
        &data,
        true,
        Arc::new(BrowserStore::in_memory(state, IdGen::with_launch(name))),
        None,
        Box::new(FileKeyStore::new(&data)),
        Arc::new(PlainFolders),
        name.into(),
        this_device_details(env!("CARGO_PKG_VERSION").into()),
    );
    engine.prepare();
    engine
}

fn flush(engine: Arc<SyncEngine>) {
    engine.run_cycle_now(false, false);
    engine.run_cycle_now(false, false);
    assert_eq!(engine.published().status.state, SyncState::Updated);
}

fn check(root: &Path, stage: &str) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new("node")
        .current_dir(repo)
        .arg("scripts/verification/sync-profiles.mjs")
        .arg(stage)
        .arg(root)
        .status()
        .unwrap();
    assert!(status.success(), "Yukon failed the {stage} check");
}

fn main() {
    assert!(yukon_platform::OsKind::current().is_mac());
    assert!(std::env::args().skip(1).eq(["--run"]), "expected --run");
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let sandbox = builder
        .prefix(".yu-f-")
        .tempdir_in(std::env::home_dir().unwrap().canonicalize().unwrap())
        .unwrap();
    let root = sandbox.path();
    let shared = root.join("Shared");
    std::fs::create_dir(&shared).unwrap();
    let folder = shared.to_str().unwrap();
    let first = profile(root, "A");
    first.turn_on(folder).unwrap();
    flush(first.clone());
    let words = Zeroizing::new(first.recovery_words().unwrap());
    let phrase = Zeroizing::new(words.join(" "));
    drop(first);
    let next = profile(root, "B");
    next.enter_phrase(folder, &phrase).unwrap();
    flush(next);
    check(root, "exchange");
    let recovered = profile(root, "C");
    recovered.enter_phrase(folder, &phrase).unwrap();
    flush(recovered);
    check(root, "recover");
    sandbox.close().unwrap();
    println!("Three profiles verified and removed");
}
