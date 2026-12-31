"""Offline cargo local-registry rehearsal. No login, upload or edits to dependency sources."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ["ruvue-parser", "ruvue-web", "ruvue-view", "ruvue-runtime", "ruvue-css", "ruvue-compiler",
            "ruvue-backend-ruvis", "ruvue-build",
            "ruvue", "ruvue-cli"]


def index_key(name):
    n = len(name)
    return Path(str(n) if n < 3 else "3/" + name[0] if n == 3 else name[:2] + "/" + name[2:4]) / name


def mirror(home, registry):
    cache = next((home / "registry/cache").glob("index.crates.io-*"))
    index = home / "registry/index" / cache.name / ".cache"
    for source in index.rglob("*"):
        if not source.is_file() or source.name in PACKAGES:
            continue
        key = source.relative_to(index)
        target = registry / "index" / key
        target.parent.mkdir(parents=True, exist_ok=True)
        records = [v for v in source.read_bytes().split(b"\0") if v.startswith(b'{"name"')]
        if not records:
            raise RuntimeError(f"Unsupported sparse cache for {key}")
        target.write_bytes(b"\n".join(records) + b"\n")
    for archive in cache.glob("*.crate"):
        if archive.name.rsplit("-", 1)[0] in PACKAGES:
            continue
        if not (registry / archive.name).exists():
            shutil.copyfile(archive, registry / archive.name)


def register(archive, registry):
    with tarfile.open(archive) as tar:
        manifest = tomllib.loads(tar.extractfile(archive.stem + "/Cargo.toml").read().decode())
    pkg = manifest["package"]
    deps = []
    for target, table in [(None, manifest), *manifest.get("target", {}).items()]:
        for label, kind in [("dependencies", "normal"), ("build-dependencies", "build"),
                            ("dev-dependencies", "dev")]:
            for name, dep in table.get(label, {}).items():
                if isinstance(dep, str):
                    dep = {"version": dep}
                if any(k in dep for k in ("path", "git", "registry")):
                    raise ValueError((pkg["name"], name, dep))
                deps.append(dict(name=name, req=dep["version"], package=dep.get("package"),
                                 features=dep.get("features", []), optional=dep.get("optional", False),
                                 default_features=dep.get("default-features", True),
                                 target=target, kind=kind, registry=None))
    row = dict(name=pkg["name"], vers=pkg["version"], deps=deps,
               cksum=hashlib.sha256(archive.read_bytes()).hexdigest(),
               features={}, features2=manifest.get("features", {}), v=2, yanked=False,
               rust_version=pkg.get("rust-version"), links=pkg.get("links"))
    target = registry / "index" / index_key(pkg["name"])
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(row) + "\n", encoding="utf8")
    shutil.copyfile(archive, registry / archive.name)
    print(archive.name, row["cksum"][:12], flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="New directory outside the source trees")
    parser.add_argument("--prime-renderer", action="store_true", help="Fetch published renderer before offline rehearsal")
    args = parser.parse_args()
    dest = args.directory.resolve()
    if dest.is_relative_to(ROOT):
        parser.error("Use an independent directory")
    dest.mkdir(parents=True, exist_ok=False)
    if args.prime_renderer:
        manifest = tomllib.loads((ROOT / "crates/ruvue/Cargo.toml").read_text(encoding="utf8"))
        dep = manifest["dependencies"]["ruvis"]
        probe = dest / "renderer"
        (probe / "src").mkdir(parents=True)
        (probe / "src/lib.rs").touch()
        (probe / "Cargo.toml").write_text(
            '[workspace]\n[package]\nname="renderer-probe"\nversion="0.0.0"\nedition="2021"\n'
            '[dependencies.ruvis]\nversion=' + json.dumps(dep["version"])
            + '\nfeatures=' + json.dumps(dep["features"]) + '\n', encoding="utf8")
        subprocess.run(["cargo", "fetch"], cwd=probe, check=True)
    registry = dest / "registry"
    registry.mkdir()
    mirror(Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")), registry)
    home = dest / "home"
    home.mkdir()
    (home / "config.toml").write_text(
        '[source.crates-io]\nreplace-with="rehearsal"\n[source.rehearsal]\nlocal-registry='
        + json.dumps(registry.as_posix()) + '\n[net]\noffline=true\n', encoding="utf8")

    manifests = []
    manifests.extend(ROOT / ("apps/cli" if p == "ruvue-cli" else "crates/" + p) / "Cargo.toml"
                     for p in PACKAGES)
    for manifest in manifests:
        pkg = tomllib.loads(manifest.read_text(encoding="utf8"))["package"]
        target = dest / "artifacts" / pkg["name"]
        options = ["--config", home / "config.toml"]
        subprocess.run(["cargo", "package", "--manifest-path", manifest, "--target-dir", target,
                        "--offline", "--no-verify", "--allow-dirty", *options],
                       cwd=manifest.parent, check=True)
        register(next((target / "package").glob("*.crate")), registry)


if __name__ == "__main__":
    main()
