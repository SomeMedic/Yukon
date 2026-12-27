import contextlib
import gzip
import hashlib
import importlib.util
import io
import os
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("viewer", Path(__file__).with_name("style_viewer.py"))
viewer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(viewer)
INDEX = b"body { margin: 0; }"
STYLE = Path(__file__).with_name("viewer.css").read_bytes()
BUNDLE = (
    b'const BACKGROUND_COLOR=4280821800;class Viewer{getBackgroundColor(){return BACKGROUND_COLOR}'
    b'init(browserApi){this.initInternal(browserApi,this.$.scroller,this.$.sizer,this.$.content);}'
    b'disconnectedCallback(){this.tracker.removeAll();super.disconnectedCallback()}}css`:host{padding:0}`'
)
PRINT = b'pdf-viewer-print getBackgroundColor(){return BACKGROUND_COLOR} css`:host{padding:0}`'


def package(styles=(INDEX,), alias=0, bundles=(BUNDLE,)):
    files = [b"<pdf-viewer>", *(gzip.compress(s, mtime=0) for s in styles + bundles), gzip.compress(PRINT, mtime=0), b"print.html"]
    header = struct.pack("<IIHH", 5, 1, len(files), 1)
    offset = len(header) + (len(files) + 1) * 6 + 4
    for n, content in enumerate(files):
        header += struct.pack("<HI", n + 1, offset)
        offset += len(content)
    return header + struct.pack("<HIHH", 0, offset, 99, alias) + b"".join(files)


class ViewerStyle(unittest.TestCase):
    def setUp(self):
        fake = patch.multiple(viewer, INDEX_SIZE=len(INDEX), INDEX_HASH=hashlib.sha256(INDEX).hexdigest(),
                              BUNDLE_SIZE=len(BUNDLE), BUNDLE_HASH=hashlib.sha256(BUNDLE).hexdigest(),
                              SHEETS=((b":host{padding:0}", b":host{padding:1px}"),))
        fake.start()
        self.addCleanup(fake.stop)
        temp = tempfile.TemporaryDirectory(prefix=".yukon-app-partial.")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        versions = self.root / "Yukon.app/Contents/Frameworks/Chromium Framework.framework/Versions"
        self.target = versions / "A/Resources/resources.pak"
        self.target.parent.mkdir(parents=True)
        (versions / "Current").symlink_to("A")
        self.target.write_bytes(package())

    def test_both_styles_change_without_affecting_print_or_aliases(self):
        data = viewer.styled(package(), STYLE)
        self.assertEqual(data[:12], package()[:12])
        entries = list(struct.iter_unpack("<HI", data[12:48]))
        self.assertEqual(entries[-1], (0, len(data)))
        self.assertEqual(data[48:52], package()[48:52])
        files = {key: data[a:b] for (key, a), (_, b) in zip(entries, entries[1:])}
        self.assertEqual(gzip.decompress(files.pop(2)), INDEX + b"\n" + STYLE)
        bundle = gzip.decompress(files.pop(3))
        self.assertIn(b'css`:host{padding:0}:host{padding:1px}`', bundle)
        self.assertIn(b'matchMedia("(prefers-color-scheme: dark)")', bundle)
        self.assertIn(b'.matches?0xff242c37:0xffeeeff1', bundle)
        self.assertIn(b'this.$.content);this.tracker.add(yukonPdfDark,"change",', bundle)
        self.assertIn(b'this.pluginController_.setBackgroundColor(this.getBackgroundColor())', bundle)
        self.assertIn(b'this.tracker.removeAll()', bundle)
        self.assertEqual(files, {1: b"<pdf-viewer>", 4: gzip.compress(PRINT, mtime=0), 5: b"print.html"})

    def test_invalid_or_ambiguous_pack_never_changes(self):
        corrupt = bytearray(package())
        corrupt[corrupt.index(b"\x1f\x8b") + 10] = 0xff
        for original in (b"", corrupt, package()[:-1], package((INDEX, INDEX)), package(alias=1), package(alias=2),
                         package(alias=9), package((b"unknown",)), b"\x04" + package()[1:], package(bundles=()),
                         package(bundles=(BUNDLE, BUNDLE)), package(bundles=(BUNDLE[:-1] + b"x",))):
            with self.subTest(size=len(original)), contextlib.redirect_stderr(io.StringIO()):
                self.target.write_bytes(original)
                viewer.apply(self.root)
                self.assertEqual(self.target.read_bytes(), original)

    def test_reject_changed_or_repeated_css_and_color_contexts(self):
        for value in (BUNDLE.replace(b"css`", b"js`"), BUNDLE + b"css`:host{padding:0}`",
                      BUNDLE.replace(b"getBackgroundColor", b"other"), BUNDLE + BUNDLE,
                      BUNDLE.replace(b"initInternal", b"changed"), BUNDLE.replace(b"removeAll", b"changed"),
                      BUNDLE + b"BACKGROUND_COLOR", BUNDLE + b"yukonPdfDark",
                      BUNDLE.replace(b"4280821800", b"4280821801"), BUNDLE[:-1]):
            with self.subTest(value=value), self.assertRaises(ValueError):
                viewer.style_bundle(value)

    def test_only_static_css_can_be_appended(self):
        with self.assertRaises(ValueError):
            viewer.style_bundle(BUNDLE[:-1] + b"${color}`")
        for rule in (b"p{color:${color}}", b"p{color:red}`"):
            with patch.object(viewer, "SHEETS", ((b":host{padding:0}", rule),)), self.assertRaises(ValueError):
                viewer.style_bundle(BUNDLE)

    def test_symlink_to_external_resources_and_non_staging_directory_rejected(self):
        outside = self.root / "core.pak"
        self.target.rename(outside)
        self.target.symlink_to(outside)
        for root in (self.root, self.root / "Yukon.app"):
            with self.assertRaises(ValueError):
                viewer.apply(root)
        self.assertEqual(outside.read_bytes(), package())

    def test_second_pass_does_not_duplicate_css_or_modify_source(self):
        outside = self.root / "core.pak"
        os.link(self.target, outside)
        original = outside.read_bytes()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            viewer.apply(self.root)
            first = self.target.read_bytes()
            self.assertNotEqual(first, original)
            viewer.apply(self.root)
        self.assertEqual(self.target.read_bytes(), first)
        self.assertEqual(outside.read_bytes(), original)


class ViewerPalette(unittest.TestCase):
    def test_styles_respect_print_preview_system_appearance_and_controls(self):
        self.assertIn(b"html:not([is-print-preview]) body", STYLE)
        self.assertIn(b"pdf-viewer#viewer", STYLE)
        self.assertIn(b"prefers-color-scheme: dark", STYLE)
        self.assertIn(b"prefers-contrast: more", STYLE)
        rules = STYLE + b"".join(style for _, style in viewer.SHEETS)
        self.assertIn(b"54px", rules)
        self.assertIn(b":focus-visible", rules)
        self.assertNotIn(b"box-sizing", viewer.FIELD)
        self.assertIn(b"--viewer-icon-ink-selected-fill-color:var(--yukon-pdf-accent)", rules)
        self.assertNotRegex(rules.lower(), rb"@import|url\(|display:|visibility:|pointer-events:|\x60|\$\{")
        self.assertNotRegex(rules.lower(), rb"opacity:(?!1[};])")


if __name__ == "__main__":
    unittest.main()
