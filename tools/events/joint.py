"""Exercise the real renderer without changing the workspace lock."""
import json
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
renderer = Path(sys.argv[1]).resolve() / "crates/ruvis"
out = root / "target/e1-joint"
(out / "src").mkdir(parents=True, exist_ok=True)
(out / "Cargo.toml").write_text("""[workspace]
[package]
name="e1-joint"
version="0.0.0"
edition="2024"
[dependencies]
ruvue-runtime={path="../../crates/ruvue-runtime"}
ruvis={path=%s,default-features=false,features=["ui"]}
[dev-dependencies]
ruvue-compiler={path="../../crates/ruvue-compiler"}
""" % json.dumps(renderer.as_posix(), ensure_ascii=False), encoding="utf-8")
(out / "src/lib.rs").write_text("""#[path="../../../crates/ruvue-backend-ruvis/src/emit/raw_input.rs"]
pub mod input;
#[cfg(test)]
#[path="../../../tools/events/joint.rs"]
mod tests;
""", encoding="utf-8")
subprocess.run(["cargo", "test", *sys.argv[2:]], cwd=out, check=True)
