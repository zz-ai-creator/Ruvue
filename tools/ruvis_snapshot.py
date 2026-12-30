"""Verify the development renderer source set, independent of a Git checkout."""
import hashlib
import json
from pathlib import Path
import re
import stat
import subprocess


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


def source_revision(directory):
    """Identify the actual renderer files for either accepted RUVIS_PATH form."""
    directory = directory.resolve(strict=True)
    if directory.name == "ruvis" and directory.parent.name == "crates":
        directory = directory.parents[1]
    digest = verify_snapshot(directory)
    if directory != LOCAL.resolve(strict=True):
        verify_snapshot(LOCAL)
    return digest


def renderer_revision(directory):
    """Additionally verify that both Cargo graphs resolve the bundled renderer."""
    import tomllib
    digest = source_revision(directory)
    packages = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf8"))["package"]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=REPO))
    for graph in (packages, metadata["packages"]):
        actual = [p for p in graph if p["name"] == "ruvis" or p["name"].startswith("ruvis-")]
        if sum(p["name"] == "ruvis" for p in actual) != 1 or any(p.get("source") for p in actual):
            raise RuntimeError("Expected a single bundled Ruvis source")
        for pkg in actual:
            if "manifest_path" in pkg and not Path(pkg["manifest_path"]).resolve().is_relative_to(LOCAL.resolve()):
                raise RuntimeError(f"Unexpected Ruvis dependency {pkg['manifest_path']}")
    return digest


def registry_revision():
    raise RuntimeError("The development Ruvis snapshot has no published registry equivalent")
