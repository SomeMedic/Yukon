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


def find_index(data, records):
    matches = []
    for i, ((_, start), (_, end)) in enumerate(zip(records, records[1:])):
        if not 18 <= end - start <= 1024 or data[start:start + 2] != b"\x1f\x8b":
            continue
        if int.from_bytes(data[end - 4:end], "little") != INDEX_SIZE:
            continue
        with gzip.GzipFile(fileobj=io.BytesIO(data[start:end])) as source:
            original = source.read(INDEX_SIZE + 1)
        if hashlib.sha256(original).hexdigest() == INDEX_HASH:
            matches.append((i, original))
    if len(matches) != 1:
        raise ValueError("expected exactly one known PDF index.css")
    return matches[0]


def styled(data, css):
    records, targets = entries(data)
    index, original = find_index(data, records)
    if index in targets:
        raise ValueError("PDF stylesheet shared with another resource")
    start, end = records[index][1], records[index + 1][1]
    source = original + b"\n" + css
    replacement = gzip.compress(source, mtime=0)
    output = bytearray(data)
    output[start:end] = replacement
    delta = len(replacement) - (end - start)
    for i in range(index + 1, len(records)):
        key, offset = records[i]
        ENTRY.pack_into(output, HEADER.size + i * ENTRY.size, key, offset + delta)
    updated, _ = entries(output)
    if gzip.decompress(output[start:updated[index + 1][1]]) != source:
        raise ValueError("invalid PDF stylesheet")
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
