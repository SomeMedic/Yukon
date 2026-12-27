import gzip
import hashlib
import io
import os
from pathlib import Path
import stat
import struct
import sys
import tempfile
import zlib


INDEX_SIZE = 317
INDEX_HASH = "7886818a5471f98716f869d4063d036a95a60482a50477198d01ad2cda936ee9"
BUNDLE_SIZE = 281920
BUNDLE_HASH = "7f272d83372ad853977c338574ba34953cba17a2589c9dcf6b05754473d3d484"
FIELD = (
    b"background:var(--yukon-pdf-field);border-radius:6px;height:26px;"
    b"box-shadow:inset 0 0 0 1px var(--yukon-pdf-line);color:var(--pdf-toolbar-text-color)"
)
FOCUS = b"input:focus-visible{outline:2px solid var(--yukon-pdf-accent);outline-offset:2px}"
SHEETS = (
    (b":host{--viewer-pdf-sidenav-width:300px;",
     b"viewer-pdf-sidenav,viewer-toolbar{--pdf-toolbar-text-color:var(--yukon-pdf-text);"
     b"--viewer-icon-focus-outline-color:var(--yukon-pdf-accent)}"
     b"viewer-toolbar{--active-button-bg:var(--yukon-pdf-active);"
     b"--viewer-icon-ink-selected-fill-color:var(--yukon-pdf-accent)}"
     b"#sidenav-container{border-inline-end-color:var(--yukon-pdf-line)}"),
    (b":host{--viewer-pdf-toolbar-height:36px;",
     b"@media (min-height:480px){:host{--viewer-pdf-toolbar-height:54px}}"
     b"#toolbar{color:var(--pdf-toolbar-text-color);box-shadow:inset 0 -1px var(--yukon-pdf-line)}"
     b"@media (min-width:960px){#toolbar{padding:0 16px}#title{margin-inline-start:12px;font-size:14px}}"
     b".vertical-separator{background:var(--yukon-pdf-line)}"
     b"#glic-summarize-button{--cr-button-text-color:var(--pdf-toolbar-text-color);--cr-hover-background-color:var(--yukon-pdf-hover)}"
     b"#zoom-controls input{" + FIELD + b"}" + FOCUS),
    (b"#content{align-items:center;color:#fff;direction:ltr;",
     b"#content{color:var(--pdf-toolbar-text-color)}input{" + FIELD + b"}" + FOCUS),
    (b":host{--sidenav-selected-tab-color:",
     b":host{--sidenav-selected-tab-color:var(--yukon-pdf-accent);background:var(--viewer-pdf-toolbar-background-color)}"
     b"#content{color:var(--pdf-toolbar-text-color);--primary-text-color:var(--pdf-toolbar-text-color)}"),
    (b":host{--focus-border-color:var(--google-blue-300);",
     b":host{--focus-border-color:var(--yukon-pdf-accent)}"
     b"canvas,canvas:hover,:host([is-active]) canvas:hover{opacity:1}"
     b"#thumbnail{box-shadow:0 0 0 1px var(--yukon-pdf-line)}"
     b"#thumbnail:hover{box-shadow:0 0 0 3px var(--yukon-pdf-active)}"
     b":host([is-active]) #pageNumber{color:var(--yukon-pdf-accent);font-weight:600}"),
    (b":host{display:block;height:100%}:host(:focus){outline:none}#thumbnails",
     b"@media (min-height:480px){viewer-thumbnail+viewer-thumbnail{padding-top:32px}}"),
    (b"cr-icon-button{--cr-icon-button-fill-color:var(--pdf-toolbar-text-color);",
     b"cr-icon-button:hover{background:var(--yukon-pdf-hover)}"
     b"viewer-bookmark{--cr-menu-background-focus-color:var(--yukon-pdf-hover)}"),
)
HEADER = struct.Struct("<IIHH")
ENTRY = struct.Struct("<HI")
ALIAS = struct.Struct("<HH")


def entries(data):
    if len(data) < HEADER.size:
        raise ValueError("truncated header")
    version, encoding, count, aliases = HEADER.unpack_from(data)
    if version != 5 or encoding != 1 or not count:
        raise ValueError("unrecognized Chromium DataPack")
    start = HEADER.size + ENTRY.size * (count + 1)
    end = start + ALIAS.size * aliases
    if end > len(data):
        raise ValueError("truncated resource index")
    records = list(ENTRY.iter_unpack(data[HEADER.size:start]))
    if records[0][1] != end or records[-1] != (0, len(data)):
        raise ValueError("invalid resource bounds")
    previous = 0
    for (key, offset), (_, limit) in zip(records, records[1:]):
        if previous >= key or offset > limit:
            raise ValueError("invalid resource order")
        previous = key
    keys = {key for key, _ in records}
    targets = set()
    for key, target in ALIAS.iter_unpack(data[start:end]):
        if key in keys or target >= count:
            raise ValueError("invalid alias")
        keys.add(key)
        targets.add(target)
    return records, targets


def find_resource(data, records, targets, size, digest):
    matches = []
    for i, ((_, start), (_, end)) in enumerate(zip(records, records[1:])):
        if not 18 <= end - start <= size + 1024 or data[start:start + 2] != b"\x1f\x8b":
            continue
        if int.from_bytes(data[end - 4:end], "little") != size:
            continue
        with gzip.GzipFile(fileobj=io.BytesIO(data[start:end])) as source:
            original = source.read(size + 1)
        if hashlib.sha256(original).hexdigest() == digest:
            matches.append((i, original))
    if len(matches) != 1 or matches[0][0] in targets:
        raise ValueError("expected one private, known PDF resource")
    return matches[0]


def style_bundle(data):
    original = b"const BACKGROUND_COLOR=4280821800;"
    getter = b"getBackgroundColor(){return BACKGROUND_COLOR}"
    init = b"this.initInternal(browserApi,this.$.scroller,this.$.sizer,this.$.content);"
    cleanup = b"disconnectedCallback(){this.tracker.removeAll();super.disconnectedCallback()}"
    if (any(data.count(token) != 1 for token in (original, getter, init, cleanup))
            or data.count(b"BACKGROUND_COLOR") != 2 or b"yukonPdfDark" in data):
        raise ValueError("unexpected PDF canvas")
    styled = data.replace(original, b'const yukonPdfDark=window.matchMedia("(prefers-color-scheme: dark)");')
    styled = styled.replace(getter, b"getBackgroundColor(){return yukonPdfDark.matches?0xff242c37:0xffeeeff1}")
    styled = styled.replace(init, init + (
        b'this.tracker.add(yukonPdfDark,"change",()=>{'
        b'this.pluginController_.setBackgroundColor(this.getBackgroundColor());'
        b'if(this.documentDimensions&&!this.viewport.pinchPhase)this.pluginController_.afterZoom()});'
    ))
    for prefix, rules in SHEETS:
        token = b"css`" + prefix
        if styled.count(token) != 1 or b"`" in rules or b"${" in rules:
            raise ValueError("unexpected PDF component")
        start = styled.index(token) + len(token)
        end = styled.index(b"`", start)
        if b"${" in styled[start:end]:
            raise ValueError("dynamic PDF stylesheet")
        styled = styled[:end] + rules + styled[end:]
    return styled


def styled(data, css):
    records, targets = entries(data)
    index, original = find_resource(data, records, targets, INDEX_SIZE, INDEX_HASH)
    bundle, script = find_resource(data, records, targets, BUNDLE_SIZE, BUNDLE_HASH)
    updates = {index: original + b"\n" + css, bundle: style_bundle(script)}
    output = bytearray(data[:records[0][1]])
    for i, (key, start) in enumerate(records):
        ENTRY.pack_into(output, HEADER.size + i * ENTRY.size, key, len(output))
        if key:
            output.extend(gzip.compress(updates[i], mtime=0) if i in updates else data[start:records[i + 1][1]])
    updated, _ = entries(output)
    for i, expected in updates.items():
        if gzip.decompress(output[updated[i][1]:updated[i + 1][1]]) != expected:
            raise ValueError("invalid PDF resource")
    return output


def staged_resource(root):
    if not root.name.startswith(".yukon-app-partial.") or root.is_symlink():
        raise ValueError("expected a temporary Yukon app directory")
    root = root.resolve(strict=True)
    versions = root / "Yukon.app/Contents/Frameworks/Chromium Framework.framework/Versions"
    version = (versions / "Current").resolve(strict=True)
    if version.parent != versions:
        raise ValueError("expected an unlinked copy of Chromium")
    path = version / "Resources/resources.pak"
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError("expected a local copy of resources.pak")
    return path


def apply(root):
    path = staged_resource(root)
    css = Path(__file__).with_name("viewer.css").read_bytes()
    data = path.read_bytes()
    try:
        output = styled(data, css)
    except (ValueError, gzip.BadGzipFile, EOFError, zlib.error) as error:
        print(f"PDF: keeping original Chromium styles ({error})", file=sys.stderr)
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        try:
            temp.write(output)
            temp.flush()
            os.fchmod(temp.fileno(), stat.S_IMODE(path.stat().st_mode))
            os.replace(temp.name, path)
        finally:
            Path(temp.name).unlink(missing_ok=True)
    print("PDF: applied Yukon viewer styles to the staged framework")


if __name__ == "__main__":
    apply(Path(sys.argv[1]))
