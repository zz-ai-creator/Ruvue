"""Exercise the emitted host against real Ruvis scene input, without a desktop window."""
import json
import os
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent
out = root / "results" / "interaction"
out.mkdir(parents=True, exist_ok=True)
# Match the renderer used by emit. The generated manifest stays in results/.
renderer = os.environ.get("RUVIS_PATH")
source = 'version = "=0.2.3"'
env = os.environ.copy()
if renderer:
    checkout = Path(renderer).resolve(strict=True)
    env["RUVIS_PATH"] = str(checkout)
    crate = checkout / "crates" / "ruvis"
    if not (crate / "Cargo.toml").is_file():
        crate = checkout
    source = "path = " + json.dumps(crate.as_posix(), ensure_ascii=False)
for name in ("Interaction", "Elements"):
    program = subprocess.check_output([Path(sys.argv[1]).resolve(), "emit", name + ".rv"], cwd=root, env=env)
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
ruvis = { @source@, features = ["desktop"] }
[profile.dev]
debug = 0
""".replace("@source@", source), encoding="utf8")
subprocess.run(["cargo", "test", "--quiet"], cwd=out, check=True)
