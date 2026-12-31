import importlib.util
import json
import os
import plistlib
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("yukon", Path(__file__).with_name("build-yukon-macos.py"))
yukon = importlib.util.module_from_spec(spec)
spec.loader.exec_module(yukon)


class MacBuild(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.out = Path(temp.name).resolve() / "dist"
        self.work = self.out / ".yukon-build"
        self.key = "a" * 40
        self.generation = "159.0.8154.112-123456789012"
        self.calls = []
        self.fault = None
        self.available = 100
        self.version = "0.3.0"
        for p in [
            patch.dict(os.environ),
            patch.object(yukon, "CORE_STORE", Path(temp.name) / "Saved Cores"),
            patch.object(yukon, "identity", side_effect=lambda: (self.key, self.generation)),
            patch.object(yukon, "free_gib", side_effect=lambda path: self.available),
            patch.object(yukon, "run", side_effect=self.command),
            patch.object(yukon, "binary_id", side_effect=lambda p: p.read_bytes()),
            patch.object(yukon, "output", return_value="1" * 40),
        ]:
            p.start()
            self.addCleanup(p.stop)

    def command(self, program, *args, **env):
        self.calls.append(args[0] if program == yukon.TREE else program)
        if self.fault == program:
            raise RuntimeError("fixture failure")
        if program == yukon.TREE:
            tree = args[args.index("--root") + 1]
            marker = tree / ".yukon-ci-tree.json"
            if args[0] == "seed":
                marker.write_text(self.generation)
            self.assertEqual(marker.read_text(), self.generation)
        elif program == "scripts/agent/engine-build":
            self.assertIn("--write-args", args)
            self.core = Path(env["CHROMIUM_SRC"]) / "out/Release_GN_arm64" / yukon.FRAMEWORK
            self.core.mkdir(parents=True, exist_ok=True)
            (self.core / yukon.ENGINE).write_text(self.key)
            (self.core / yukon.ENGINE).chmod(0o755)
        elif program == "scripts/build-gpui-macos.sh":
            self.assertIn("--release", args)
            self.assertIn("--strict-engine", args)
            self.assertNotIn("--no-framework", args)
            self.guard = env.get("AC_CARGO_FLOOR_GB")
            self.assertEqual(env["YUKON_LOCKED_BUILD"], "1")
            self.packaged = args[args.index("--framework") + 1]
            self.assertEqual((self.packaged / yukon.ENGINE).read_text(), self.key)
            contents = Path(args[args.index("--out") + 1]) / "Yukon.app/Contents"
            (contents / "MacOS").mkdir(parents=True)
            (contents / "MacOS/yukon").write_text(self.version)
            (contents / "MacOS/yukon").chmod(0o755)
            plist = {"CFBundleShortVersionString": self.version, "CFBundleVersion": "12"}
            (contents / "Info.plist").write_bytes(plistlib.dumps(plist))
            if self.fault != "missing blocker":
                blocker = contents / "Resources/Extensions/ublock"
                (blocker / "assets").mkdir(parents=True)
                (blocker / "manifest.json").write_text("{}")
                phishing = {"off": self.fault == "phishing disabled", "content": "filters",
                            "contentURL": "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt"}
                (blocker / "assets/assets.json").write_text(json.dumps({"curben-phishing": phishing}))
            embedded = contents / "Frameworks" / yukon.FRAMEWORK / yukon.ENGINE
            embedded.parent.mkdir(parents=True)
            if self.fault == "link":
                embedded.symlink_to(self.core / yukon.ENGINE)
            else:
                embedded.write_text("other" if self.fault == "mismatch" else self.key)
                embedded.chmod(0o755)
        elif program == "lipo":
            self.assertEqual(args[1:], ("-verify_arch", "arm64"))
            self.assertTrue(args[0].is_file())
        elif program == "codesign":
            self.assertIn("--strict", args)
        else:
            self.fail(program)

    def make(self):
        self.calls.clear()
        yukon.build(self.out, self.work, False)

    def receipt(self):
        return json.loads((self.out / "Yukon-build.json").read_text())

    def test_check_only_writes_nothing(self):
        yukon.build(self.out, self.work, True)
        self.assertFalse(self.out.exists())
        self.assertFalse(self.calls)

    def test_low_space_stops_before_download(self):
        self.available = 6
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()
        self.assertFalse(self.calls)
        self.assertFalse(self.out.exists())

    def test_only_a_verified_repeat_package_uses_the_smaller_disk_budget(self):
        self.make()
        self.assertIsNone(self.guard)
        os.environ.pop("AC_CARGO_FLOOR_GB", None)
        self.available = 12
        release = self.work / "cargo/release"
        (release / "build").mkdir(parents=True)
        driver = release / "yukon"
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()
        driver.write_text("warm executable")
        driver.chmod(0o755)
        self.make()
        self.assertNotIn("scripts/agent/engine-build", self.calls)
        self.assertEqual(self.guard, "10")
        os.environ["AC_CARGO_FLOOR_GB"] = "16"
        self.make()
        self.assertIsNone(self.guard)
        self.available = 11.9
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()
        self.available = 12
        self.key = "b" * 40
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()

    def test_warm_release_uses_saved_engine_without_the_chromium_tree(self):
        self.make()
        saved = yukon.saved_path(self.key, self.generation)
        shutil.rmtree(self.work)
        self.available = 12
        self.version = "0.4.0"
        os.environ.pop("AC_CARGO_FLOOR_GB", None)
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()
        release = self.work / "cargo/release"
        (release / "build").mkdir(parents=True)
        driver = release / "yukon"
        driver.write_text("warm executable")
        driver.chmod(0o755)
        self.make()
        self.assertEqual(self.packaged, saved)
        self.assertEqual(self.guard, "10")
        self.assertEqual(self.receipt()["version"], self.version)
        self.available = 11.9
        with self.assertRaisesRegex(RuntimeError, "Insufficient space"):
            self.make()

    def test_version_change_reuses_engine(self):
        self.make()
        self.assertEqual(self.calls[:3], ["seed", "warm", "scripts/agent/engine-build"])
        self.assertEqual(self.receipt()["engineKey"], self.key)
        self.assertEqual(self.receipt()["engineSha256"], yukon.sha256(self.core / yukon.ENGINE))
        self.available = 22
        self.version = "0.3.1"
        self.make()
        self.assertEqual(self.calls, ["scripts/build-gpui-macos.sh", "lipo", "codesign"])
        self.assertEqual(self.receipt()["version"], self.version)

    def test_saved_engine_survives_loss_of_build_cache(self):
        self.make()
        original = self.receipt()
        saved = yukon.saved_path(self.key, self.generation)
        self.assertFalse((saved / yukon.ENGINE).samefile(self.core / yukon.ENGINE))
        shutil.rmtree(self.work)
        self.available = 22
        self.calls.clear()
        yukon.build(self.out, self.work, True)
        self.assertFalse(self.work.exists())
        self.assertFalse(self.calls)
        self.make()
        self.assertEqual(self.packaged, saved)
        self.assertEqual(self.receipt(), original)
        self.assertEqual(self.calls, ["scripts/build-gpui-macos.sh", "lipo", "codesign"])

    def test_archive_is_checked_before_use(self):
        self.make()
        saved = yukon.saved_path(self.key, self.generation)
        shutil.rmtree(self.work)
        (saved / "resource").write_text("unexpected")
        with self.assertRaisesRegex(RuntimeError, "integrity"):
            self.make()
        self.assertFalse(self.calls)

    def test_saved_engine_preserves_framework_links_and_recovers_old_cache(self):
        self.make()
        saved = yukon.saved_path(self.key, self.generation)
        shutil.rmtree(saved.parent)
        (self.core / "Versions/A").mkdir(parents=True)
        (self.core / "Versions/Current").symlink_to("A")
        (self.core / "Versions/A/data").write_text("test")
        stamp = self.core.parents[5] / ".yukon-core.json"
        yukon.record(stamp, {"engineKey": self.key, "frameworkSha256": yukon.framework_hash(self.core)})
        self.make()
        self.assertTrue((saved / "Versions/Current").is_symlink())
        shutil.rmtree(self.work)
        self.assertEqual((saved / "Versions/Current/data").read_text(), "test")
        self.assertNotIn("scripts/agent/engine-build", self.calls)

    def test_incomplete_or_external_copy_is_never_published(self):
        self.make()
        saved = yukon.saved_path(self.key, self.generation)
        shutil.rmtree(saved.parent)
        (self.core / "escape").symlink_to(self.out / "Yukon-build.json")
        stamp = self.core.parents[5] / ".yukon-core.json"
        yukon.record(stamp, {"engineKey": self.key, "frameworkSha256": yukon.framework_hash(self.core)})
        with self.assertRaisesRegex(RuntimeError, "Non-portable"):
            self.make()
        self.assertFalse(saved.parent.exists())
        self.assertFalse(self.calls)

    def test_saved_engine_is_complete_before_app_packaging(self):
        self.fault = "scripts/build-gpui-macos.sh"
        with self.assertRaisesRegex(RuntimeError, "fixture failure"):
            self.make()
        shutil.rmtree(self.work)
        self.fault = None
        self.make()
        self.assertNotIn("seed", self.calls)
        self.assertEqual(self.packaged, yukon.saved_path(self.key, self.generation))

    def test_new_key_updates_warm_tree_and_new_generation_seeds(self):
        self.make()
        self.key = "b" * 40
        self.make()
        self.assertEqual(self.calls[0], "warm")
        self.assertEqual(self.receipt()["engineKey"], self.key)
        self.generation = "160.0.0.1-123456789012"
        self.make()
        self.assertEqual(self.calls[0], "seed")
        self.assertEqual(self.receipt()["chromium"], "160.0.0.1")

    def test_tampered_framework_cannot_be_reused(self):
        self.make()
        (self.core / "resource").write_text("unexpected")
        self.assertFalse(yukon.cached(self.core, self.core.parents[5] / ".yukon-core.json", self.key))
        with self.assertRaisesRegex(RuntimeError, "integrity"):
            self.make()
        self.assertFalse(self.calls)

    def test_bad_engine_signing_and_build_failures_keep_previous_release(self):
        self.make()
        old = self.receipt()
        self.version = "0.3.2"
        for failure in ["scripts/build-gpui-macos.sh", "link", "mismatch", "codesign", "scripts/agent/engine-build"]:
            with self.subTest(failure=failure):
                self.fault = failure
                if failure == "scripts/agent/engine-build":
                    self.key = "c" * 40
                with self.assertRaises(RuntimeError):
                    self.make()
                self.assertEqual(self.receipt(), old)
                self.assertEqual((self.out / "Yukon.app/Contents/MacOS/yukon").read_text(), "0.3.0")

    def test_no_replacement_without_active_phishing_defaults(self):
        self.make()
        old = self.receipt()
        self.version = "0.3.1"
        for fault in ("missing blocker", "phishing disabled"):
            with self.subTest(fault=fault):
                self.fault = fault
                with self.assertRaisesRegex(RuntimeError, "uBlock Origin"):
                    self.make()
                self.assertEqual(self.receipt(), old)

    def test_unmanaged_output_is_protected(self):
        (self.out / "Yukon.app").mkdir(parents=True)
        with self.assertRaisesRegex(RuntimeError, "unmanaged"):
            self.make()
        self.assertFalse(self.calls)

    def test_install_rollback(self):
        self.make()
        with tempfile.TemporaryDirectory(dir=self.out) as stage:
            stage = Path(stage)
            (stage / "Yukon.app").mkdir()
            with self.assertRaises(OSError):
                yukon.install(stage, self.out)
        self.assertEqual((self.out / "Yukon.app/Contents/MacOS/yukon").read_text(), "0.3.0")


class HostTools(unittest.TestCase):
    @unittest.skipUnless(yukon.platform.system() == "Darwin" and yukon.platform.machine() == "arm64", "Mac")
    def test_translation_shim_typechecks_with_installed_sdk(self):
        sources = sorted((yukon.ROOT / "crates/yukon-app/swift/translate").glob("*.swift"))
        self.assertTrue(sources)
        yukon.run("xcrun", "swiftc", "-parse-as-library", "-typecheck", "-module-name", "YukonTranslate",
                  "-target", "arm64-apple-macos12.0", "-swift-version", "5", *sources)

    @unittest.skipUnless(yukon.platform.system() == "Darwin" and yukon.platform.machine() == "arm64", "Mac")
    def test_real_macho_uuid_survives_signing(self):
        with tempfile.TemporaryDirectory() as folder:
            driver = Path(folder) / "demo"
            subprocess.run(["xcrun", "clang", "-x", "c", "-", "-o", driver],
                           input=b"int main(void) { return 0; }", check=True)
            yukon.run("lipo", driver, "-verify_arch", "arm64")
            original = yukon.binary_id(driver)
            yukon.run("codesign", "--force", "--sign", "-", driver)
            yukon.run("codesign", "--verify", "--strict", driver)
            self.assertEqual(yukon.binary_id(driver), original)


if __name__ == "__main__":
    unittest.main()
