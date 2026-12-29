"""Verify the development renderer source set, independent of a Git checkout."""
import hashlib
import json
from pathlib import Path
import re
import stat


REPO = Path(__file__).resolve().parents[1]
LOCAL = REPO / "vendor/ruvis"
INVENTORY = REPO / "crates/ruvue-build/src/ruvis-snapshot.sha256"


def verify_source_set(root, inventory):
    """Hash only real files found by traversal. Manifest paths are never opened."""
    raw = inventory.read_bytes()
    expected = {}
    for line in raw.decode("utf8").splitlines():
        match = re.fullmatch(r"([a-f0-9]{64})  (.+)", line)
        if not match or match[2] in expected:
            raise ValueError(f"Invalid Ruvis source record: {line}")
        expected[match[2]] = match[1]
    for name in (".cargo", "build.rs", "rust-toolchain", "rust-toolchain.toml"):
        entry = root / name
        if entry.exists() or entry.is_symlink():
            raise ValueError(f"Unexpected Ruvis input: {entry}")
    pending = [root / name for name in ("Cargo.toml", "crates", "vendor")]
    while pending:
        item = pending.pop()
        info = item.lstat()
        if (stat.S_ISLNK(info.st_mode) or
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise ValueError(f"Unexpected Ruvis link: {item}")
        if stat.S_ISDIR(info.st_mode):
            pending.extend(item.iterdir())
            continue
        digest = expected.pop(item.relative_to(root).as_posix(), None)
        if not digest or not stat.S_ISREG(info.st_mode) or hashlib.sha256(item.read_bytes()).hexdigest() != digest:
            raise ValueError(f"Unexpected or modified Ruvis file: {item}")
    if expected:
        raise ValueError(f"Missing Ruvis file: {min(expected)}")
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def verify_snapshot(root):
    digest = verify_source_set(root, INVENTORY)
    if digest != json.loads((REPO / "tools/ci-baseline.json").read_bytes())["renderer"]:
        raise ValueError("Ruvis inventory differs from the pinned digest")
    return digest
