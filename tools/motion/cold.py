"""Check public renderer archives and a fresh generated host outside the checkout."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

repo = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve(strict=True)
lab = Path(sys.argv[2]).resolve()
if lab.is_relative_to(repo) or lab.exists():
    raise ValueError("Supply an unused directory outside the repository")
lab.mkdir(parents=True)
home = lab / "cargo"
cache = lab / "hosts"
env = {k: v for k, v in os.environ.items() if not k.startswith(
    ("RUVUE_", "RUVIS_", "CARGO_REGISTRIES_", "CARGO_SOURCE_", "CARGO_NET_",
     "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")
)}
env.update(CARGO_HOME=str(home), RUVUE_CACHE_DIR=str(cache),
           CARGO_TARGET_DIR=str(lab / "target"))
registry = "registry+https://github.com/rust-lang/crates.io-index"
wanted = {"ruvis": "0.2.6", "ruvis-gles": "0.2.2"}


def packages(lock):
    return tomllib.loads(lock.read_text(encoding="utf8"))["package"]


def check(lock, names):
    for name in names:
        [item] = [p for p in packages(lock) if p["name"] == name]
        [official] = [p for p in packages(repo / "Cargo.lock") if p["name"] == name]
        assert item["source"] == official["source"] == registry, item
        assert item["version"] == official["version"] == wanted[name], item
        [archive] = (home / "registry/cache").glob(f"index.crates.io-*/{name}-{wanted[name]}.crate")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        assert digest == official["checksum"] == item["checksum"], item
        print(lock, name, item["version"], digest, flush=True)


(lab / "Cargo.toml").write_text("""[workspace]
[package]
name = "cold-renderer"
version = "0.0.0"
edition = "2024"
[dependencies]
ruvis = { version = "=0.2.6", features = ["desktop", "gles"] }
""")
(lab / "src").mkdir()
(lab / "src/main.rs").write_text("fn main() { let _ = ruvis::ui::MotionProperty::Gradient; }")
subprocess.run(["cargo", "check"], cwd=lab, env=env, check=True)
check(lab / "Cargo.lock", wanted)
for file in ("Tracks.rv", "tracks.css"):
    shutil.copyfile(repo / "examples/motion" / file, lab / file)
for t in (0, 500):
    subprocess.run([cli, "render", "Tracks.rv", "--advance-ms", str(t),
                    "--output", f"at-{t}.png"], cwd=lab, env=env, check=True)
assert (lab / "at-0.png").read_bytes() != (lab / "at-500.png").read_bytes()
[lock] = (cache / "hosts").glob("*/Cargo.lock")
check(lock, ["ruvis"])
assert "MotionProperty" in lock.with_name("main.rs").read_text(encoding="utf8")
print("Fresh registry motion host OK", flush=True)
