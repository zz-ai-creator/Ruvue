"""Check a verified renderer and a fresh generated host outside the checkout."""
import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tomllib

repo = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--renderer", choices=["software", "gpu"], default="software",
                    help="features for the cold build, followed by two CPU renders")
args = parser.parse_args()
cli = args.cli.resolve(strict=True)
lab = args.output.resolve()
snapshot = runpy.run_path(str(repo / "tools/ruvis_snapshot.py"))
local = snapshot["LOCAL"]
crate = local / "crates/ruvis"
if args.renderer == "gpu" and (not local.is_dir() or os.name != "nt"):
    parser.error("the GPU build requires Windows and the local Skia renderer")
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
features = ["desktop"]
if local.is_dir():
    revision = snapshot["verify_snapshot"](local)
    env["RUVIS_PATH"] = str(crate)
    dependency = "path = " + json.dumps(crate.as_posix(), ensure_ascii=False)
    if args.renderer == "gpu":
        features.append("gpu")
    expected_source = None
else:
    revision = json.loads((repo / "tools/ci-baseline.json").read_bytes())["renderer"]
    git = "https://github.com/zz-ai-creator/Ruvis.git"
    dependency = f'git = "{git}", rev = "{revision}"'
    expected_source = f"git+{git}?rev={revision}#{revision}"


def check(lock):
    packages = tomllib.loads(lock.read_text(encoding="utf8"))["package"]
    [item] = [p for p in packages if p["name"] == "ruvis"]
    assert item.get("source") == expected_source and item["version"] == "0.2.6", item
    if expected_source is None:
        manifest = tomllib.loads(lock.with_name("Cargo.toml").read_text(encoding="utf8"))
        dep = manifest["dependencies"]["ruvis"]
        assert (lock.parent / dep["path"]).samefile(crate), dep
        assert snapshot["verify_snapshot"](local) == revision
    print(lock, "ruvis", item["version"], revision, flush=True)


(lab / "Cargo.toml").write_text(f"""[workspace]
[package]
name = "cold-renderer"
version = "0.0.0"
edition = "2024"
[dependencies]
ruvis = {{ {dependency}, features = {json.dumps(features)} }}
""", encoding="utf8")
(lab / "src").mkdir()
(lab / "src/main.rs").write_text("fn main() { let _ = ruvis::ui::MotionProperty::Gradient; }")
subprocess.run(["cargo", "check"], cwd=lab, env=env, check=True)
check(lab / "Cargo.lock")
for file in ("Tracks.rv", "tracks.css"):
    shutil.copyfile(repo / "examples/motion" / file, lab / file)
for t in (0, 500):
    subprocess.run([cli, "render", "Tracks.rv", "--advance-ms", str(t),
                    "--output", f"at-{t}.png"], cwd=lab, env=env, check=True)
assert (lab / "at-0.png").read_bytes() != (lab / "at-500.png").read_bytes()
[lock] = (cache / "hosts").glob("*/Cargo.lock")
check(lock)
assert "MotionProperty" in lock.with_name("main.rs").read_text(encoding="utf8")
print("Fresh motion host OK", revision, flush=True)
