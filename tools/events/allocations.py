"""Run the isolated Rust allocator probe without changing workspace dependencies."""
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "event-allocations"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    runtime = json.dumps((ROOT / "crates/ruvue-runtime").as_posix())
    probe = json.dumps(Path(__file__).with_suffix(".rs").resolve().as_posix())
    (OUT / "Cargo.toml").write_text(f"""[workspace]
[package]
name = "event-allocations"
version = "0.1.0"
edition = "2024"
[[bin]]
name = "event-allocations"
path = {probe}
[dependencies]
stats_alloc = "=0.1.10"
ruvue-runtime = {{ path = {runtime} }}
""", encoding="utf-8")
    if not (OUT / "Cargo.lock").exists():
        (OUT / "Cargo.lock").write_bytes((ROOT / "Cargo.lock").read_bytes())
    subprocess.run(["cargo", "run", "--release", *sys.argv[1:]], cwd=OUT, check=True)


if __name__ == "__main__":
    main()
