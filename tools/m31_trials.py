"""Replay the M31 task in a disposable directory. Usage: python tools/m31_trials.py CLI"""
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O to enable verification")

root = Path(__file__).resolve().parents[1]
cli = Path(sys.argv[1]).resolve()


def run(*args, fail=False):
    p = subprocess.run([cli, *args, "--json"], cwd=root, capture_output=True, timeout=600)
    if bool(p.returncode) != fail:
        raise RuntimeError(p.stdout[:900], p.stderr[:900])
    return json.loads(p.stdout)


with TemporaryDirectory() as temp:
    app = Path(temp) / "App.rv"
    scenario = Path(temp) / "test.json"
    src = (root / "examples/counter/Rust.rv").read_text(encoding="utf8")
    assert src.count("saturating_add(1)") == 1
    trial = src.replace("saturating_add(1)", "saturating_add(3)")
    steps = [{"assertVisible": "Value: 0"}, {"click": "Increment"}, {"assertVisible": "Value: 3"},
             {"click": "Increment"}, {"assertVisible": "Value: 6"}, {"click": "Double"},
             {"assertVisible": "Value: 12"}]
    scenario.write_text(json.dumps(steps), encoding="utf8")
    app.write_text(trial, encoding="utf8")
    assert run("check", app)["ok"]
    result = run("test", app, "--engine", "native", "--scenario", scenario)
    assert result["ok"] and len(result["steps"]) == len(steps) and all(x["ok"] for x in result["steps"])
    print("Increment by three: 7 steps", flush=True)
    app.write_text(trial.replace('v-model="enabled"', 'v-model="summary"'), encoding="utf8")
    bad = run("check", app, fail=True)
    assert not bad["ok"] and bad["diagnostics"]
    error = bad["diagnostics"][0]
    assert error["code"] == "RV9001" and "writable Bool" in error["message"]
    print(error["code"], error["message"])
    app.write_text(trial, encoding="utf8")
    assert run("check", app)["ok"]
    print("Recovered")
