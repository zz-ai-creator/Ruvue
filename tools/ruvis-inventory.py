"""Check the public source baseline and optionally compare with a Ruvis Git tree."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib

from ruvis_snapshot import LOCAL, REPO, source_revision

BASE = REPO / "tools/api-baseline.json"


def verify_git(path, revision):
    # Git blobs avoid Windows checkout CRLF conversion. Never execute checkout code.
    def git(*args):
        return subprocess.check_output(["git", "-C", path, *args]).decode().strip()
    if git("rev-parse", "HEAD") != revision or git("status", "--porcelain", "--", "Cargo.toml", "crates", "vendor"):
        raise SystemExit("Expected clean Ruvis sources at " + revision)
    tree = git("ls-tree", "-r", revision, "--", "Cargo.toml", "crates", "vendor")
    blobs = {}
    for row in tree.splitlines():
        mode, kind, oid, name = row.split(maxsplit=3)
        if kind != "blob" or mode not in ("100644", "100755"):
            raise SystemExit("Unexpected source entry " + name)
        blobs[name] = oid
    for name, oid in blobs.items():
        data = (LOCAL / name).read_bytes()
        if hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() != oid:
            raise SystemExit("Ruvis source mismatch " + name)
    return set(blobs)


def inventory(show=False):
    manifest = tomllib.loads((LOCAL / "crates/ruvis/Cargo.toml").read_text("utf8"))
    meta = manifest["package"]["metadata"]["ruvis"]
    profile = tomllib.loads((REPO / "crates/ruvue-build/src/registry-ruvis.toml").read_text("utf8"))
    package = profile["package"]
    expected = package["metadata"]["ruvis"]
    for field in ("name", "version"):
        if manifest["package"][field] != package[field]:
            raise SystemExit("Renderer package mismatch " + field)
    if meta["contract"] != expected["contract"] or set(profile["features"]) != set(manifest["features"]):
        raise SystemExit("Renderer protocol or feature mismatch")
    if expected != meta:
        raise SystemExit("Renderer capability profile mismatch")
    result = dict(version=package["version"], protocol=meta["contract"], renderer=source_revision(LOCAL),
                  features=sorted(manifest["features"]), declarations={})
    files = {}
    for crate in (LOCAL / "crates/ruvis", *(REPO / "crates" / n for n in
            ("ruvue", "ruvue-web", "ruvue-runtime", "ruvue-quickjs", "ruvue-v8"))):
        files[crate.name] = sorted(path.relative_to(REPO).as_posix() for path in (crate / "src").rglob("*.rs"))
    paths = [path for group in files.values() for path in group]
    raw = subprocess.check_output(["cargo", "run", "--locked", "--quiet", "-p", "ruvue-compiler",
        "--example", "api_surface"], input=("\n".join(paths)+"\n").encode(), cwd=REPO)
    parsed = {}
    for line in raw.decode().split("\n"):
        if line:
            path, record = line.split("\t", 1)
            parsed.setdefault(path, []).append(record)
    for name, group in files.items():
        records = [path+" "+record for path in group for record in parsed.get(path, [])]
        if not records:
            raise SystemExit(f"No declarations in {name}")
        result["declarations"][name] = dict(count=len(records),
            sha256=hashlib.sha256("\n".join(records).encode()).hexdigest())
        if show:
            print(name, *records, sep="\n")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", nargs="?", type=Path)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--list", action="store_true")
    args = parser.parse_args()
    data = inventory(args.list)
    revision = re.search(r"commit .([0-9a-f]{40}).", (REPO / "vendor/README.md").read_text("utf8"))[1]
    data["revision"] = revision
    if args.checkout:
        from ruvis_snapshot import INVENTORY
        if verify_git(args.checkout, revision) != {s.split("  ", 1)[1] for s in INVENTORY.read_text().splitlines()}:
            raise SystemExit("Ruvis file sets differ")
    if args.write:
        BASE.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf8", newline="\n")
    elif data != json.loads(BASE.read_bytes()):
        raise SystemExit("API baseline changed. Review --list before --write.")
    print(revision, data["renderer"])
