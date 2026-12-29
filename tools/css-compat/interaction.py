"""Exercise the emitted host against real Ruvis scene input, without a desktop window."""
import json
import os
import subprocess
import sys
import tomllib
from pathlib import Path

# Compile the emitted code against the same renderer that the CLI inspected.
renderer = 'git = "https://github.com/zz-ai-creator/Ruvis.git", rev = "1e48f5220a5675af9ee790430e84cf640c16cc89"'
gpu = []
local = Path(__file__).resolve().parents[3] / "Ruvis-current/crates/ruvis"
if os.getenv("RUVIS_PATH") or (local / "Cargo.toml").is_file():
    crate = Path(os.environ.get("RUVIS_PATH") or local).resolve(strict=True)
    if (crate / "crates/ruvis/Cargo.toml").is_file():
        crate = crate / "crates/ruvis"
    os.environ["RUVIS_PATH"] = str(crate)
    if "gpu" in tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf8"))["features"]:
        gpu = ["ruvis/gpu"]
    renderer = "path = " + json.dumps(crate.as_posix(), ensure_ascii=False)

root = Path(__file__).resolve().parent
out = root / "results" / "interaction"
out.mkdir(parents=True, exist_ok=True)
for name in ("Interaction", "Elements"):
    program = subprocess.check_output([Path(sys.argv[1]).resolve(), "emit", name + ".rv"], cwd=root)
    tests = (root / (name.lower() + "_test.rs")).read_bytes()
    (out / (name.lower() + ".rs")).write_bytes(program + b"\n" + tests)
(out / "Cargo.toml").write_text("""[workspace]
[package]
name = "css-interaction-probe"
edition = "2024"
version = "0.0.0"
publish = false
[[bin]]
name = "interaction"
path = "interaction.rs"
[[bin]]
name = "elements"
path = "elements.rs"
[features]
gpu = %s
script = []
[dependencies]
ruvis = { %s, features = ["desktop"] }
ruvue-runtime = { path = %s }
[profile.dev]
debug = 0
""" % (json.dumps(gpu), renderer, json.dumps((root.parents[1] / "crates/ruvue-runtime").as_posix())), encoding="utf8")
subprocess.run(["cargo", "test", "--quiet"], cwd=out, check=True)
