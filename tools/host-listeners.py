"""Test registry listeners, optional local renderer and optional pre-0.2.3 fallback."""
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1] / "examples/host-api"
cli = Path(sys.argv[1]).resolve()
cases = [([], "lifecycle")]
cases.extend((["--ruvis-path", path], case) for path, case in zip(sys.argv[2:], ["lifecycle", "legacy"]))
for renderer, case in cases:
    env = os.environ.copy()
    env.pop("RUVIS_PATH", None)
    for engine in ["quickjs", "v8"]:
        scenario = root / (case + ".json")
        data = json.loads(subprocess.run(
            [cli, "test", root / "Lifecycle.rv", "--engine", engine, *renderer,
             "--scenario", scenario, "--json"], env=env, capture_output=True, encoding="utf-8"
        ).stdout)
        assert data["ok"], data.get("diagnostics")
        assert len(data["steps"]) == len(json.loads(scenario.read_text()))
        print(case, engine, len(data["steps"]), data["executable"], flush=True)
