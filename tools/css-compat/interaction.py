"""Exercise the emitted host against real Ruvis scene input, without a desktop window."""
import json
import os
import subprocess
import sys
from pathlib import Path

# Compile the emitted code against the same renderer that the CLI inspected.
renderer = 'git = "https://github.com/zz-ai-creator/Ruvis.git", rev = "e35345f10e3b2dd4d2c5bc49985f2c98d58fb27f"'
if os.getenv("RUVIS_PATH"):
    crate = Path(os.environ["RUVIS_PATH"]).resolve(strict=True)
    if (crate / "crates/ruvis/Cargo.toml").is_file():
        crate = crate / "crates/ruvis"
    os.environ["RUVIS_PATH"] = str(crate)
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
gles = []
script = []
[dependencies]
ruvis = { %s, features = ["desktop"] }
ruvue-runtime = { path = %s }
[profile.dev]
debug = 0
""" % (renderer, json.dumps((root.parents[1] / "crates/ruvue-runtime").as_posix())), encoding="utf8")
subprocess.run(["cargo", "test", "--quiet"], cwd=out, check=True)
