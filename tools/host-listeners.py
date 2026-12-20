"""Test registry and optional local Ruvis 0.2.3 listeners."""
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1] / "examples/host-api"
cli = Path(sys.argv[1]).resolve()
cases = [([], "lifecycle")]
paths = sys.argv[2:] or ([os.environ["RUVIS_PATH"]] if os.environ.get("RUVIS_PATH") else [])
cases.extend((["--ruvis-path", path], "lifecycle") for path in paths)
for renderer, case in cases:
    env = os.environ.copy()
    env.pop("RUVIS_PATH", None)
    for engine in ["quickjs", "v8"]:
        scenario = root / (case + ".json")
        data = json.loads(subprocess.run(
            [cli, "test", root / "Lifecycle.rv", "--engine", engine, *renderer,
             "--scenario", scenario, "--json"], env=env, capture_output=True, encoding="utf-8"
        ).stdout)
        if not renderer:
            assert not data["ok"] and any("Standard events require Ruvis raw-input" in d["message"] for d in data["diagnostics"]),data
            print("registry without input preview rejected", engine, flush=True)
            continue
        assert data["ok"], data.get("diagnostics")
        assert len(data["steps"]) == len(json.loads(scenario.read_text()))
        print(case, engine, len(data["steps"]), data["executable"], flush=True)
