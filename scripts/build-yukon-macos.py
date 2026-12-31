import argparse
import fcntl
import hashlib
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLATFORM = "mac-arm64"
FRAMEWORK = "Chromium Framework.framework"
ENGINE = "Chromium Framework"
TREE = "scripts/engine/ci/tree.sh"
GIB = 1024 ** 3
CORE_STORE = Path.home() / "Library/Application Support/YukonBuild/YukonCore"


def output(*args):
    return subprocess.check_output(args, text=True, cwd=ROOT).strip()


def run(*args, **env):
    subprocess.run(args, check=True, cwd=ROOT, env={**os.environ, **env})


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as src:
        for chunk in iter(lambda: src.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def framework_hash(path):
    digest = hashlib.sha256()
    for entry in sorted(path.rglob("*")):
        if entry.is_symlink():
            value = "link " + os.readlink(entry)
        elif entry.is_file():
            value = sha256(entry)
        else:
            continue
        digest.update(os.fsencode(entry.relative_to(path)) + b"\0" + os.fsencode(value) + b"\0")
    return digest.hexdigest()


def identity():
    args = ("engine/engine-key.sh", "--platform", "macos")
    paths = output(*args, "--paths").splitlines()
    require(paths, "Missing engine input list")
    dirty = output("git", "status", "--porcelain", "--untracked-files=all", "--", *paths)
    require(not dirty, "Commit engine changes before building an exact YukonCore:\n" + dirty)
    key = output(*args, "HEAD")
    generation = output("python3", "scripts/engine/ci/plan.py", "--generation-only", "--only", PLATFORM)
    require(re.fullmatch(r"[a-f0-9]{40}", key), "Invalid engine key")
    require(re.fullmatch(r"value=\d+\.\d+\.\d+\.\d+-[a-f0-9]{12}", generation), "Invalid generation")
    return key, generation.split("=")[1]


def toolchain():
    require((platform.system(), platform.machine()) == ("Darwin", "arm64"), "Use an Apple Silicon Mac")
    node = os.environ.get("YUKON_NODE") or output("git", "config", "--local", "--default", "", "--get", "yukon.node")
    if node:
        require(Path(node).is_absolute() and Path(node).name == "node", "Expected an absolute path to node")
        os.environ["PATH"] = str(Path(node).parent) + os.pathsep + os.environ["PATH"]
    if shutil.which("rustup"):
        cargo = output("rustup", "which", "cargo")
        os.environ["PATH"] = str(Path(cargo).parent) + os.pathsep + os.environ["PATH"]
    pin = re.search(r'channel\s*=\s*"([^"]+)"', (ROOT / "rust-toolchain.toml").read_text())[1]
    for command in ("cargo", "rustc"):
        require(output(command, "--version").split()[1] == pin, f"{command} {pin} required")
    require(int(output("node", "--version").lstrip("v").split(".")[0]) >= 24, "Node.js 24+ required")
    print(output("xcodebuild", "-version").splitlines()[0], "SDK", output("xcrun", "--show-sdk-version"),
          "Rust", pin, "Node", output("node", "--version"), flush=True)
    output("xcrun", "metal", "--version")
    output("cargo", "metadata", "--offline", "--locked", "--no-deps", "--format-version", "1")
    run("node", "scripts/engine/upstream-pins.mjs", "--check")


def free_gib(path):
    while not path.exists():
        path = path.parent
    return shutil.disk_usage(path).free / GIB


def read_record(path):
    try:
        data = json.loads(path.read_text())
        return data if isinstance(data, dict) else {}
    except (FileNotFoundError, ValueError):
        return {}


def record(path, data):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as dest:
        json.dump(data, dest, sort_keys=True, indent=2)
        dest.write("\n")
    os.replace(dest.name, path)


def cached(framework, stamp, key):
    data = read_record(stamp)
    return (data.get("engineKey") == key and os.access(framework / ENGINE, os.X_OK)
            and data.get("frameworkSha256") == framework_hash(framework))


def saved_path(key, generation):
    return CORE_STORE / PLATFORM / generation / key / FRAMEWORK


def saved_core(key, generation):
    framework = saved_path(key, generation)
    folder = framework.parent
    if not os.path.lexists(folder):
        return None
    stamp = folder / "YukonCore.json"
    data = read_record(stamp)
    require(not folder.is_symlink() and not framework.is_symlink() and not stamp.is_symlink()
            and data.get("generation") == generation and data.get("platform") == PLATFORM
            and cached(framework, stamp, key), f"Saved YukonCore integrity check failed: {folder}")
    return framework


def preserve_core(framework, stamp, key, generation):
    folder = saved_path(key, generation).parent
    if os.path.lexists(folder):
        saved_core(key, generation)
        return
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent, prefix=".saving-") as tmp:
        stage = Path(tmp) / key
        copy = stage / FRAMEWORK
        shutil.copytree(framework, copy, symlinks=True)
        for entry in copy.rglob("*"):
            if entry.is_symlink():
                require(not os.path.isabs(os.readlink(entry)) and copy.resolve() in entry.resolve(strict=True).parents,
                        f"Non-portable link in YukonCore: {entry}")
        require(cached(copy, stamp, key), "YukonCore changed during backup")
        record(stage / "YukonCore.json", {**read_record(stamp), "generation": generation, "platform": PLATFORM})
        try:
            stage.rename(folder)
        except OSError:
            if not saved_core(key, generation):
                raise
    print(f"Saved YukonCore: {folder}", flush=True)


def build_core(tree, generation, framework, stamp, key):
    src = tree / "chromium_git/chromium/src"
    args = ("--root", tree, "--platform", PLATFORM, "--generation", generation)
    record(stamp, {"building": key})
    if not (tree / ".yukon-ci-tree.json").exists():
        run(TREE, "seed", *args)
    run(TREE, "warm", *args)
    run("scripts/agent/engine-build", "--write-args", "chrome_framework",
        AC_TARGET_OS="mac", AC_TARGET_CPU="arm64", AC_CHROMIUM_BUILD=str(tree),
        AC_LOCK_ROOT=str(tree / ".locks"), CHROMIUM_SRC=str(src), AC_SERIES_BASE=str(tree / "series-base"))
    require(identity() == (key, generation), "Engine inputs changed during compilation. Run make again.")
    require(os.access(framework / ENGINE, os.X_OK), "Engine build did not produce a framework")
    run("lipo", framework / ENGINE, "-verify_arch", "arm64")
    record(stamp, {"engineKey": key, "frameworkSha256": framework_hash(framework)})


def binary_id(path):
    line = output("xcrun", "dwarfdump", "--uuid", path)
    match = re.search(r"UUID: ([0-9A-Fa-f-]+) \(arm64\)", line)
    require(match, f"No arm64 UUID for {path}")
    return match[1]


def package(stage, framework, key, generation, compact=False):
    guard = {"AC_CARGO_FLOOR_GB": "10"} if compact and "AC_CARGO_FLOOR_GB" not in os.environ else {}
    run("scripts/build-gpui-macos.sh", "--release", "--brand", "release", "--strict-engine",
        "--arch", "arm64", "--framework", framework, "--out", stage, YUKON_DEFER_SIGNING="0",
        YUKON_WARM_SEED="0", YUKON_LOCKED_BUILD="1", **guard)
    app = stage / "Yukon.app"
    contents = app / "Contents"
    driver = contents / "MacOS/yukon"
    embedded = contents / "Frameworks" / FRAMEWORK / ENGINE
    require(app in embedded.resolve(strict=True).parents and os.access(embedded, os.X_OK),
            "The engine must be embedded in Yukon.app")
    require(app in driver.resolve(strict=True).parents and os.access(driver, os.X_OK), "Missing Yukon executable")
    blocker = contents / "Resources/Extensions/ublock"
    registry = blocker / "assets/assets.json"
    require((blocker / "manifest.json").is_file() and registry.is_file(),
            "Missing uBlock Origin. Check the cached extension or connect to download it.")
    phishing = json.loads(registry.read_text(encoding="utf-8")).get("curben-phishing", {})
    require(phishing.get("content") == "filters" and not phishing.get("off") and
            phishing.get("contentURL") == "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt",
            "Missing or unexpected uBlock Origin phishing protection")
    run("lipo", driver, "-verify_arch", "arm64")
    require(binary_id(framework / ENGINE) == binary_id(embedded), "Unexpected engine in Yukon.app")
    run("codesign", "--verify", "--deep", "--strict", app)
    require(identity() == (key, generation), "Engine changed during packaging. Run make again.")
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    record(stage / "Yukon-build.json", {
        "version": info["CFBundleShortVersionString"], "build": info["CFBundleVersion"],
        "platform": PLATFORM, "commit": output("git", "rev-parse", "HEAD"),
        "chromium": generation.split("-")[0], "generation": generation, "engineKey": key,
        "engineSha256": sha256(framework / ENGINE), "embeddedEngineSha256": sha256(embedded),
        "executableSha256": sha256(driver),
    })


def install(stage, out):
    app = out / "Yukon.app"
    old = stage / "previous.app"
    if app.exists():
        app.rename(old)
    try:
        (stage / app.name).rename(app)
        (stage / "Yukon-build.json").replace(out / "Yukon-build.json")
    except OSError:
        if app.exists():
            app.rename(stage / app.name)
        if old.exists():
            old.rename(app)
        raise


def build(out, work, check):
    key, generation = identity()
    tree = work / (PLATFORM + "-" + generation)
    framework = tree / "chromium_git/chromium/src/out/Release_GN_arm64" / FRAMEWORK
    stamp = tree / ".yukon-core.json"
    require(not tree.is_symlink(), "Refusing a linked build tree")
    owner = tree / ".yukon-local"
    if tree.exists():
        require(owner.is_file() and owner.read_text() == generation, "Refusing an unmanaged engine tree")
    reuse = cached(framework, stamp, key)
    require(reuse or read_record(stamp).get("engineKey") != key,
            "YukonCore cache integrity check failed. Select a fresh YUKON_BUILD_DIR.")
    saved = saved_core(key, generation) if not reuse else None
    warm = (tree / ".yukon-ci-tree.json").is_file()
    engine_ready = reuse or saved is not None
    required = 20 if engine_ready else 35 if warm else 80
    release = work / "cargo/release"
    driver = release / "yukon"
    last = read_record(out / "Yukon-build.json") if engine_ready else {}
    if (engine_ready and last.get("engineKey") == key and last.get("generation") == generation
            and (out / "Yukon.app").is_dir() and driver.resolve() == driver
            and driver.is_file() and os.access(driver, os.X_OK) and (release / "build").is_dir()):
        required = 12
    space = free_gib(work)
    print(f"YukonCore {key} · {generation} · {'reuse' if reuse else 'saved core' if saved else 'incremental' if warm else 'from source'}")
    print(f"{work} · {space:.1f} GiB free · {required} GiB minimum\nOutput: {out / 'Yukon.app'}", flush=True)
    require(space >= required and free_gib(out) >= 3,
            "Insufficient space. Use a larger volume, e.g. make YUKON_BUILD_DIR=/Volumes/SSD/Yukon")
    require(not (out / "Yukon.app").is_symlink() and not (out / "Yukon-build.json").is_symlink(),
            "Refusing a linked destination")
    if (out / "Yukon.app").exists():
        receipt = read_record(out / "Yukon-build.json")
        binary = out / "Yukon.app/Contents/MacOS/yukon"
        require(receipt.get("platform") == PLATFORM and binary.is_file()
                and receipt.get("executableSha256") == sha256(binary),
                "An unmanaged or modified Yukon.app exists here. Select a dedicated YUKON_BUILD_DIR.")
    if check:
        return
    out.mkdir(parents=True, exist_ok=True)
    work.mkdir(parents=True, exist_ok=True)
    os.environ.update(CARGO_TARGET_DIR=str(work / "cargo"), AC_REPO=str(ROOT), TMPDIR=str(work / "tmp"))
    (work / "tmp").mkdir(exist_ok=True)
    if saved:
        framework = saved
    elif not reuse:
        if not tree.exists():
            tree.mkdir()
            owner.write_text(generation)
        build_core(tree, generation, framework, stamp, key)
    if not saved:
        preserve_core(framework, stamp, key, generation)
    with tempfile.TemporaryDirectory(dir=out, prefix=".yukon-") as folder:
        stage = Path(folder)
        package(stage, framework, key, generation, compact=required == 12 and space < 20)
        install(stage, out)
    print(f"Verified {out / 'Yukon.app'}\nReceipt: {out / 'Yukon-build.json'}")


def main():
    parser = argparse.ArgumentParser(description="Build the complete Yukon browser on Apple Silicon")
    parser.add_argument("--check", action="store_true", help="check tools, inputs and space without compiling")
    args = parser.parse_args()
    toolchain()
    out = Path(os.environ.get("YUKON_BUILD_DIR", ROOT / "build")).expanduser().resolve()
    if Path("/Volumes") in out.parents:
        require(len(out.parts) >= 4 and Path(*out.parts[:3]).is_mount(), "Mount the build volume first")
    require(out != ROOT and out != Path.home() and out != Path("/"), "Select a dedicated build directory")
    require(not any(base == out or base in out.parents for base in
                    [Path("/Applications"), Path("/System"), Path.home() / "Applications"]),
            "Build outside installed application directories")
    work = out / ".yukon-build"
    if ROOT in out.parents:
        work = Path.home() / "Library/Caches/YukonBuild" / hashlib.sha256(os.fsencode(out)).hexdigest()[:12]
    require(not work.is_symlink(), "Refusing a linked work directory")
    if args.check:
        return build(out, work, True)
    if free_gib(work) < 20:
        build(out, work, True)
    work.mkdir(parents=True, exist_ok=True)
    with (work / ".lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        build(out, work, False)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
        sys.exit(f"Yukon build stopped: {error}")
