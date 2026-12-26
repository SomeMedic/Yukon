use std::os::unix::fs::symlink;

use super::fixtures::{executable, installed_stub, packaged_stub, runtime};
use super::*;

fn scratch() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    (dir, root)
}

#[test]
fn the_packages_link_to_the_launch_script_counts() {
    let (_dir, root) = scratch();
    let launch = runtime(&root.join("usr"));
    std::fs::create_dir_all(root.join("usr/bin")).unwrap();
    symlink("../lib/yukon/yukon-launch", root.join("usr/bin/yukon")).unwrap();
    assert!(is_yukon_launcher(&root.join("usr/bin/yukon")));
    let alias = root.join("usr/bin/x-www-browser");
    symlink(&launch, &alias).unwrap();
    assert!(!is_yukon_launcher(&alias));
}

#[test]
fn the_installers_stub_counts_only_when_its_prefix_holds_yukon() {
    let (_dir, root) = scratch();
    let prefix = root.join("opt/yukon-prefix");
    let target = runtime(&prefix);
    executable(&prefix.join("bin/yukon"), &installed_stub(&prefix));
    assert_eq!(
        installed_launcher(&prefix.join("lib/yukon/yukon")),
        Some(target)
    );
    symlink("lib/yukon/yukon-launch", prefix.join("AppRun")).unwrap();
    assert!(installed_launcher(&prefix.join("lib/yukon/yukon")).is_none());
    let stub = root.join("usr/bin/yukon");
    executable(&stub, &installed_stub(&prefix));
    assert!(is_yukon_launcher(&stub));
    executable(&stub, &installed_stub(&root.join("nowhere")));
    assert!(!is_yukon_launcher(&stub));
    executable(&stub, &installed_stub(Path::new("/$HOME")));
    assert!(!is_yukon_launcher(&stub));
}

#[test]
fn the_tarballs_own_stub_counts_beside_its_runtime() {
    let (_dir, root) = scratch();
    runtime(&root.join("usr/local"));
    let stub = root.join("usr/local/bin/yukon");
    executable(&stub, packaged_stub());
    assert!(is_yukon_launcher(&stub));
    let elsewhere = root.join("usr/sbin/yukon");
    executable(&elsewhere, packaged_stub());
    assert!(!is_yukon_launcher(&elsewhere));
}

#[test]
fn other_programs_named_yukon_never_count() {
    let (_dir, root) = scratch();
    let launch = runtime(&root.join("usr"));
    let other = root.join("usr/bin/yukon");
    executable(&other, "#!/bin/sh\necho someone else\n");
    assert!(!is_yukon_launcher(&other));
    executable(
        &other,
        &format!("{}\necho and more\n", installed_stub(&root.join("usr"))),
    );
    assert!(!is_yukon_launcher(&other));
    std::fs::remove_file(root.join("usr/lib/yukon/yukon")).unwrap();
    std::fs::remove_file(&other).unwrap();
    symlink(&launch, &other).unwrap();
    assert!(
        !is_yukon_launcher(&other),
        "a launch script with no browser beside it"
    );
    let renamed = root.join("lib/yukon/other-launch");
    executable(&renamed, "#!/bin/sh\n");
    executable(&root.join("lib/yukon/yukon"), "browser");
    assert!(!is_yukon_launcher(&renamed));
    assert!(!is_yukon_launcher(&root.join("missing")));
}

#[test]
fn the_stubs_are_the_ones_the_installers_write() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/linux");
    let install = std::fs::read_to_string(scripts.join("install.sh")).unwrap();
    let written = format!(
        "printf '{}%s{}' \"$prefix\"",
        INSTALLED_STUB_START.replace('\n', "\\n"),
        INSTALLED_STUB_END.replace('\n', "\\n")
    );
    assert!(install.contains(&written), "install.sh writes {written}");
    let package = std::fs::read_to_string(scripts.join("package.py")).unwrap();
    let packed = format!(
        "launcher.write_text('{}')",
        PACKAGED_STUB.replace('\n', "\\n")
    );
    assert!(package.contains(&packed), "package.py writes {packed}");
    let formats = std::fs::read_to_string(scripts.join("linux_formats.py")).unwrap();
    assert!(formats.contains("(usr / 'bin/yukon').symlink_to('../lib/yukon/yukon-launch')"));
}
