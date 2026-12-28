import argparse
import importlib.util
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("build", Path(__file__).with_name("build-yukon-macos.py"))
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)
require, run = build.require, build.run
RECEIPT = "Yukon-build.json"
LAYOUT = build.ROOT / "scripts/dmg"


def stem(meta):
    fields = {
        "version": r"[0-9]+\.[0-9]+\.[0-9]+", "build": r"[0-9]+", "platform": "mac-arm64",
        "chromium": r"[0-9]+(?:\.[0-9]+){3}", "generation": r"[0-9]+(?:\.[0-9]+){3}-[a-f0-9]{12}",
        "commit": r"[a-f0-9]{40}", "engineKey": r"[a-f0-9]{40}", "engineSha256": r"[a-f0-9]{64}",
        "embeddedEngineSha256": r"[a-f0-9]{64}", "executableSha256": r"[a-f0-9]{64}",
    }
    require(isinstance(meta, dict), "Invalid build receipt")
    for key, pattern in fields.items():
        require(isinstance(meta.get(key), str) and re.fullmatch(pattern, meta[key]), f"Invalid receipt field {key}")
    require(meta["generation"].startswith(meta["chromium"] + "-"), "Engine generation mismatch")
    return f"Yukon-{meta['version']}-{meta['build']}-{meta['platform']}"


def validate_app(app, meta):
    require(app.is_dir() and not app.is_symlink(), f"Expected a local Yukon.app in {app.parent}")
    for entry in app.rglob("*"):
        if entry.is_symlink():
            require(not os.path.isabs(os.readlink(entry)) and app in entry.resolve(strict=True).parents,
                    f"Non-portable link in Yukon.app: {entry}")
    contents = app / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    expected = dict(CFBundleName="Yukon", CFBundleDisplayName="Yukon", CFBundleIdentifier="dev.yukon.browser",
                    CFBundlePackageType="APPL", CFBundleExecutable="yukon", CFBundleIconFile="AppIcon",
                    CFBundleShortVersionString=meta["version"], CFBundleVersion=meta["build"])
    for key, value in expected.items():
        require(info.get(key) == value, f"Unexpected {key} in {app}")
    schemes = {s for row in info.get("CFBundleURLTypes", []) for s in row.get("CFBundleURLSchemes", [])}
    documents = {s for row in info.get("CFBundleDocumentTypes", []) for s in row.get("LSItemContentTypes", [])}
    require({"http", "https", "file"} <= schemes, "Missing web or local URL handlers")
    require({"public.html", "com.adobe.pdf"} <= documents, "Missing HTML or PDF handlers")
    with (contents / "Resources/AppIcon.icns").open("rb") as icon:
        require(icon.read(4) == b"icns" and int.from_bytes(icon.read(4), "big") == os.fstat(icon.fileno()).st_size,
                "Invalid application icon")
    for binary, key in ((contents / "MacOS/yukon", "executableSha256"),
                        (contents / "Frameworks" / build.FRAMEWORK / build.ENGINE, "embeddedEngineSha256")):
        require(os.access(binary, os.X_OK) and build.sha256(binary) == meta[key], f"Receipt mismatch for {binary}")
        run("lipo", binary, "-verify_arch", "arm64")
    run("codesign", "--verify", "--deep", "--strict", app)


def layout_files(app):
    return {".background.tiff": LAYOUT / "background.tiff", ".DS_Store": LAYOUT / "DS_Store",
            ".VolumeIcon.icns": app / "Contents/Resources/AppIcon.icns"}


def create_image(app, image):
    with tempfile.TemporaryDirectory(prefix=".yukon-layout-", dir=image.parent) as folder:
        source = Path(folder)
        run("ditto", app, source / app.name)
        (source / "Applications").symlink_to("/Applications")
        for name, path in layout_files(app).items():
            shutil.copyfile(path, source / name)
        run("hdiutil", "create", "-quiet", "-volname", "Yukon", "-srcfolder", source, "-fs", "HFS+",
            "-format", "ULFO", image)
    run("codesign", "--sign", "-", "--timestamp=none", image)


def validate_volume(mount, meta):
    require({p.name for p in mount.iterdir() if not p.name.startswith(".")} == {"Applications", "Yukon.app"},
            "Unexpected DMG contents")
    shortcut = mount / "Applications"
    require(shortcut.is_symlink() and os.readlink(shortcut) == "/Applications", "Invalid Applications shortcut")
    app = mount / "Yukon.app"
    validate_app(app, meta)
    for name, path in layout_files(app).items():
        file = mount / name
        require(file.is_file() and not file.is_symlink() and build.sha256(file) == build.sha256(path),
                f"Invalid Finder layout asset {name}")


def check_image(image, meta):
    run("codesign", "--verify", "--strict", image)
    run("hdiutil", "verify", "-quiet", image)
    with tempfile.TemporaryDirectory(prefix="yukon-dmg-") as folder:
        mount = Path(folder).resolve()
        run("hdiutil", "attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, image)
        try:
            require(os.statvfs(mount).f_flag & os.ST_RDONLY, "DMG was not mounted read-only")
            validate_volume(mount, meta)
        finally:
            run("hdiutil", "detach", "-quiet", mount)


def checksums(*files):
    return "".join(f"{build.sha256(path)}  {path.name}\n" for path in files)


def package(root, output):
    app = root / "Yukon.app"
    receipt = root / RECEIPT
    require(receipt.is_file() and not receipt.is_symlink(), f"Expected {receipt}")
    raw = receipt.read_bytes()
    meta = json.loads(raw)
    name = stem(meta)
    destination = output / name
    require(not any(parent.suffix == ".app" or parent in (Path("/Applications"), Path("/System"),
                    Path.home() / "Applications") for parent in destination.parents),
            "Choose an output directory outside installed apps and system directories")
    if Path("/Volumes") in output.parents:
        require(len(output.parts) >= 4 and Path(*output.parts[:3]).is_mount(), "Mount the output volume first")
    validate_app(app, meta)
    image = destination / (name + ".dmg")
    if os.path.lexists(destination):
        files = (image, destination / RECEIPT, destination / "SHA256SUMS")
        require(not destination.is_symlink() and all(f.is_file() and not f.is_symlink() for f in files)
                and files[1].read_bytes() == raw and files[2].read_text() == checksums(*files[:2]),
                f"Existing package differs. Select a new --output-dir: {destination}")
        check_image(image, meta)
        return image
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".yukon-package-", dir=output) as folder:
        stage = Path(folder) / name
        stage.mkdir()
        dmg = stage / image.name
        create_image(app, dmg)
        check_image(dmg, meta)
        (stage / RECEIPT).write_bytes(raw)
        (stage / "SHA256SUMS").write_text(checksums(dmg, stage / RECEIPT))
        stage.rename(destination)
    return image


def main():
    parser = argparse.ArgumentParser(description="Package a verified local Apple Silicon Yukon build without publishing")
    parser.add_argument("--output-dir", type=Path, help="parent of the versioned package folder")
    args = parser.parse_args()
    root = Path(os.environ.get("YUKON_BUILD_DIR", build.ROOT / "build")).expanduser().resolve()
    output = (args.output_dir or root).expanduser().resolve()
    print("Verified personal DMG:", package(root, output))


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, plistlib.InvalidFileException, subprocess.CalledProcessError) as error:
        sys.exit(f"Yukon packaging stopped: {error}")
