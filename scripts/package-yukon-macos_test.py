import importlib.util
import json
import plistlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("package", Path(__file__).with_name("package-yukon-macos.py"))
pkg = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pkg)


class PersonalImage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.app = self.root / "Yukon.app"
        self.receipt = self.root / "Yukon-build.json"
        self.destination = self.root / "packages"
        self.driver = self.app / "Contents/MacOS/yukon"
        self.engine = self.app / "Contents/Frameworks/Chromium Framework.framework/Chromium Framework"
        self.icon = self.app / "Contents/Resources/AppIcon.icns"
        self.plist = self.app / "Contents/Info.plist"
        for path in (self.driver, self.engine, self.icon):
            path.parent.mkdir(parents=True)
            path.write_bytes(b"icns" + (8 + len(path.name)).to_bytes(4, "big") + path.name.encode())
            path.chmod(0o755)
        self.info = dict(CFBundleShortVersionString="0.3.0", CFBundleVersion="13773", CFBundleName="Yukon",
                         CFBundleDisplayName="Yukon", CFBundleExecutable="yukon", CFBundleIconFile="AppIcon",
                         CFBundleIdentifier="dev.yukon.browser", CFBundlePackageType="APPL",
                         CFBundleURLTypes=[dict(CFBundleURLSchemes=["http", "https", "file"])],
                         CFBundleDocumentTypes=[dict(LSItemContentTypes=["public.html", "com.adobe.pdf"])])
        self.plist.write_bytes(plistlib.dumps(self.info))
        self.meta = dict(version="0.3.0", build="13773", chromium="159.0.8154.112", platform="mac-arm64",
                         commit="1" * 40, generation="159.0.8154.112-" + "2" * 12, engineKey="3" * 40,
                         executableSha256=pkg.build.sha256(self.driver), engineSha256="4" * 64,
                         embeddedEngineSha256=pkg.build.sha256(self.engine))
        self.receipt.write_text(json.dumps(self.meta))
        self.calls = []
        mock = patch.object(pkg, "run", side_effect=lambda *args: self.calls.append(args))
        mock.start()
        self.addCleanup(mock.stop)

    def test_version_name_and_architecture(self):
        pkg.validate_app(self.app, self.meta)
        self.assertIn(("codesign", "--verify", "--deep", "--strict", self.app), self.calls)
        for binary in (self.driver, self.engine):
            self.assertIn(("lipo", binary, "-verify_arch", "arm64"), self.calls)

    def test_receipt_is_not_a_path_or_a_guess(self):
        for key, value in (("version", "../old"), ("build", "1/2"), ("build", 12),
                           ("commit", "bad"), ("engineKey", None), ("platform", "win"),
                           ("chromium", "159"), ("generation", "158.0.8154.112-" + "2" * 12)):
            with self.subTest(field=key), self.assertRaises(RuntimeError):
                pkg.stem({**self.meta, key: value})

    def test_modified_metadata_is_rejected(self):
        for key, value in (("CFBundleName", "Yukon Dev"), ("CFBundleIconFile", "../icon"),
                           ("CFBundleExecutable", "other"), ("CFBundleVersion", "13774"),
                           ("CFBundleIdentifier", "wrong"), ("CFBundleShortVersionString", "0.2.0"),
                           ("CFBundleURLTypes", [{"CFBundleURLSchemes": ["http", "file"]}]),
                           ("CFBundleDocumentTypes", [])):
            self.plist.write_bytes(plistlib.dumps({**self.info, key: value}))
            with self.subTest(field=key), self.assertRaises(RuntimeError):
                pkg.validate_app(self.app, self.meta)

    def test_modified_executables_and_icon_are_rejected(self):
        for file in (self.driver, self.engine, self.icon):
            initial = file.read_bytes()
            file.write_bytes(b"changed")
            with self.subTest(path=file), self.assertRaises(RuntimeError):
                pkg.validate_app(self.app, self.meta)
            file.write_bytes(initial)

    def test_no_external_links_and_no_linked_receipt(self):
        link = self.app / "Contents/Resources/extra"
        link.symlink_to(self.receipt)
        with self.assertRaises(RuntimeError):
            pkg.validate_app(self.app, self.meta)
        link.unlink()
        original = self.receipt.rename(self.root / "elsewhere.json")
        self.receipt.symlink_to(original)
        with self.assertRaises(RuntimeError):
            pkg.package(self.root, self.destination)

    def test_rejects_output_inside_app(self):
        with self.assertRaises(RuntimeError):
            pkg.package(self.root, self.app / "Contents/packages")
        self.assertFalse((self.app / "Contents/packages").exists())

    def test_existing_incomplete_output_not_replaced(self):
        old = self.destination / pkg.stem(self.meta)
        old.mkdir(parents=True)
        (old / "keep").write_text("sentinel")
        with self.assertRaises(RuntimeError):
            pkg.package(self.root, self.destination)
        self.assertEqual((old / "keep").read_text(), "sentinel")

    def test_failed_verification_does_not_publish(self):
        with patch.object(pkg, "create_image", side_effect=lambda app, image: image.write_bytes(b"image")), \
                patch.object(pkg, "check_image", side_effect=RuntimeError("broken")):
            with self.assertRaisesRegex(RuntimeError, "broken"):
                pkg.package(self.root, self.destination)
        self.assertEqual(list(self.destination.iterdir()), [])

    def test_success_reverify_and_tamper(self):
        with patch.object(pkg, "create_image", side_effect=lambda app, image: image.write_bytes(b"image")) as create, \
                patch.object(pkg, "check_image") as check:
            path = pkg.package(self.root, self.destination)
            self.assertEqual(path.name, "Yukon-0.3.0-13773-mac-arm64.dmg")
            self.assertEqual(path.parent.name, path.stem)
            self.assertEqual((path.parent / self.receipt.name).read_bytes(), self.receipt.read_bytes())
            self.assertEqual(pkg.package(self.root, self.destination), path)
            self.assertEqual(create.call_count, 1)
            self.assertEqual(check.call_count, 2)
            path.write_bytes(b"tampered")
            with self.assertRaises(RuntimeError):
                pkg.package(self.root, self.destination)
            self.assertEqual(path.read_bytes(), b"tampered")

    def test_corrupt_icon_length(self):
        self.icon.write_bytes(b"icns" + b"1234")
        with self.assertRaisesRegex(RuntimeError, "icon"):
            pkg.validate_app(self.app, self.meta)

    def test_layout_checks_what_finder_displays(self):
        source = self.root / "volume"
        source.mkdir()
        self.app.rename(source / "Yukon.app")
        shortcut = source / "Applications"
        shortcut.symlink_to("/Applications")
        with self.assertRaisesRegex(RuntimeError, "layout"):
            pkg.validate_volume(source, self.meta)
        for name in ("DS_Store", "background.tiff"):
            (source / ("." + name)).write_bytes((pkg.build.ROOT / "scripts/dmg" / name).read_bytes())
        icon = source / "Yukon.app/Contents/Resources/AppIcon.icns"
        (source / ".VolumeIcon.icns").write_bytes(icon.read_bytes())
        pkg.validate_volume(source, self.meta)
        shortcut.unlink()
        shortcut.symlink_to("/System")
        with self.assertRaisesRegex(RuntimeError, "Applications"):
            pkg.validate_volume(source, self.meta)

    def test_bad_mounted_volume_still_detaches(self):
        image = self.root / "bad.dmg"
        with self.assertRaises(RuntimeError):
            pkg.check_image(image, self.meta)
        attach, = [c for c in self.calls if c[:2] == ("hdiutil", "attach")]
        for flag in ("-nobrowse", "-readonly", "-noautoopen"):
            self.assertIn(flag, attach)
        self.assertEqual(self.calls[-1][:2], ("hdiutil", "detach"))
        self.assertEqual(self.calls[-1][-1], attach[attach.index("-mountpoint") + 1])


if __name__ == "__main__":
    unittest.main()
