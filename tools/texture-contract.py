"""Run the v1 contract against a supplied Ruvis checkout, without editing either lockfile."""
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
if len(sys.argv) != 2:
    raise SystemExit("usage: python tools/texture-contract.py PATH_TO_RUVIS")
ruvis = Path(sys.argv[1]).resolve() / "crates" / "ruvis"
if not (ruvis / "Cargo.toml").is_file():
    raise SystemExit("Expected a Ruvis checkout")
project = root / "target" / "texture-contract"
project.mkdir(parents=True, exist_ok=True)


def path(value):
    return json.dumps(value.as_posix(), ensure_ascii=False)


manifest = f"""[workspace]
[package]
name = "texture-contract"
version = "0.0.0"
edition = "2024"
publish = false

[[bin]]
name = "texture-contract"
path = {path(root / "tools" / "texture-contract.rs")}

[dependencies]
ruvue-runtime = {{ path = {path(root / "crates" / "ruvue-runtime")}, features = ["texture"] }}
ruvis = {{ path = {path(ruvis)}, features = ["texture"] }}
"""
(project / "Cargo.toml").write_text(manifest, encoding="utf-8")
env = os.environ.copy()
env.setdefault("CARGO_TARGET_DIR", str(root / "target"))
subprocess.run(["cargo", "run", "--offline"], cwd=project, env=env, check=True)
