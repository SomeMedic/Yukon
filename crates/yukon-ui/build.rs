use std::env;
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

#[path = "src/settings/keyword_phrase_table.rs"]
mod keyword_phrase_table;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/settings/keyword_phrase_table.rs");
    println!("cargo:rerun-if-changed=src/settings/keyword_phrases.json");
    let (Ok(manifest), Ok(out_dir)) = (env::var("CARGO_MANIFEST_DIR"), env::var("OUT_DIR")) else {
        panic!("cargo sets CARGO_MANIFEST_DIR and OUT_DIR for build scripts");
    };
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_wallpaper_reader(Path::new(&out_dir));
    }
    let source = Path::new(&manifest).join("src/settings/keyword_phrases.json");
    let text = std::fs::read_to_string(&source)
        .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
    let table = keyword_phrase_table::parse(&text)
        .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
    let mut rust = String::from("pub static PHRASES: &[(&str, &[&str])] = &[\n");
    for (id, phrases) in &table {
        let _ = writeln!(rust, "    ({id:?}, &{phrases:?}),");
    }
    rust.push_str("];\n");
    let out = Path::new(&out_dir).join("keyword_phrases.rs");
    std::fs::write(&out, rust).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}

fn build_wallpaper_reader(out_dir: &Path) {
    let source = "src/wallpaper/movie/reader.m";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    println!("cargo:rerun-if-env-changed=SDKROOT");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        other => panic!("unsupported macOS target {other:?}"),
    };
    let version = env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "14.0".into());
    let target = format!("{arch}-apple-macos{version}");
    let object = out_dir.join("wallpaper.o");
    let archive = out_dir.join("libyukon_wallpaper.a");
    let xcrun = |args: &[&str]| {
        let mut cmd = Command::new("xcrun");
        cmd.args(["--sdk", "macosx"]).args(args);
        cmd
    };
    let compiled = xcrun(&[
        "clang",
        "-target",
        &target,
        "-fobjc-arc",
        "-fobjc-exceptions",
        "-O2",
        "-c",
        source,
        "-o",
    ])
    .arg(&object)
    .status();
    assert!(
        compiled.is_ok_and(|s| s.success()),
        "compiling {source} failed"
    );
    let archived = xcrun(&["libtool", "-static", "-o"])
        .arg(archive)
        .arg(object)
        .status();
    assert!(
        archived.is_ok_and(|s| s.success()),
        "archiving {source} failed"
    );
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=yukon_wallpaper");
    println!("cargo:rustc-link-lib=objc");
    for name in [
        "AVFoundation",
        "Foundation",
        "CoreGraphics",
        "CoreMedia",
        "CoreVideo",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
}
