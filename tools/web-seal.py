"""Frozen Web API gate. Run without --core for desktop and application acceptance."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--core", action="store_true", help="CI checks without a desktop")
parser.add_argument("--tsc-js", type=Path, help="Path to TypeScript lib/tsc.js if tsc is not on PATH")
parser.add_argument("--cli", type=Path, help="Use a prebuilt matching CLI")
args = parser.parse_args()
if not __debug__:
    raise SystemExit("Acceptance requires Python assertions")
os.environ.pop("PYTHONOPTIMIZE", None)
os.environ["PYTHONUTF8"] = "1"
os.environ["RUVUE_DEV_ROOT"] = str(ROOT)
py = sys.executable


def run(*cmd, **kwargs):
    print("+", *cmd, flush=True)
    try:
        return subprocess.run(cmd, check=True, timeout=3600, **kwargs)
    except subprocess.CalledProcessError as error:
        if error.stdout:
            print(error.stdout.decode("utf8", errors="replace")[-3000:], file=sys.stderr)
        raise


# The syntax/value crates must remain usable without the compiler, host or VM.
metadata = json.loads(run("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1",
                          stdout=subprocess.PIPE).stdout)
packages = {pkg["name"]: pkg for pkg in metadata["packages"]}
for name, required in {
    "ruvue-css": set(), "ruvue-web": set(), "ruvue-view": {"ruvue-web"},
    "ruvue-compiler": {"ruvue-css", "ruvue-view", "ruvue-parser", "ruvue-web"},
    "ruvue-backend-ruvis": {"ruvue-css", "ruvue-view", "ruvue-compiler"},
    "ruvue-runtime": {"ruvue-view", "ruvue-web"},
}.items():
    local = {d["name"] for d in packages[name]["dependencies"]
             if d["kind"] != "dev" and (d["name"] in packages or d["name"] in {"ruvis", "ruvue-v8", "v8", "rquickjs", "rquickjs-sys"})}
    if local != required:
        raise SystemExit(f"Unexpected dependencies for {name}: {sorted(local)}")

# Lock the complete transitive declaration surface, including standalone
# EventTarget and its use in event fields. Normalize CRLF before comparison.
for name, digest in {
    "ruvue": "74f9000c65593b0a89f3c7f106faaa670333e0c36ffb512ab5473e7b7f27273f",
    "dispatch": "7ddfc3113bb8621fe6bef3437a30b47250a5787c198ddb3c471ca86d334d91a4",
    "events": "13e033025fc05891d78e5307f1548397285841976c925374ed8abbd8696bbefc",
}.items():
    surface = Path(f"types/{name}.d.ts").read_text(encoding="utf8").encode()
    if hashlib.sha256(surface).hexdigest() != digest:
        raise SystemExit(f"Public declaration drift in {name}.d.ts from E10. Review before changing the contract.")
if args.cli:
    cli = args.cli.resolve()
else:
    run("cargo", "build", "--locked", "-p", "ruvue-cli")
    cli = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")

run(py, "tools/web-no-poll.py")
run(py, "tools/docs.py", cli, "--check")
run("node", "--expose-gc", "tools/web-bindings.cjs")
tsc = ["node", args.tsc_js] if args.tsc_js else [shutil.which("tsc") or "tsc"]
run(*tsc, "--strict", "--noEmit", "--target", "ES2022", "tools/web-api-contract.ts")
if args.tsc_js:
    run(py, "tools/events/field_types.py", args.tsc_js)
run("cargo", "test", "--locked", "-p", "ruvue-runtime", "--features", "network-images",
    "--test", "web_members", "--test", "web_geometry", "--test", "resource_teardown",
    "--lib", "-p", "ruvue-build", "-p", "ruvue-backend-ruvis", "-p", "ruvue-css", "-p", "ruvue-compiler", "-p", "ruvue-view", "-p", "ruvue-web")
run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "cli", "mounted_api_is_project_independent")
if args.core:
    print("Core checks passed. Desktop acceptance not run.")
    sys.exit(0)
if not os.getenv("RUVIS_PATH") and os.getenv("RUVUE_VERIFY_REGISTRY") != "1":
    raise SystemExit("Set RUVIS_PATH to the raw-input checkout for desktop tests")
# Exercise the generated preview's one-shot worker-start notification.
for engine in ("quickjs", "v8"):
    tree = run(cli, "tree", "tools/performance/App.rv", "--engine", engine, "--json",
               env=dict(os.environ,RUVUE_DEV_HOST="off"), stdout=subprocess.PIPE)
    preview = json.loads(tree.stdout)["executable"]
    steps = [{"wheel": {"at": [400, 300], "deltaY": 2632}},
             {"clickAndScroll": "Row 100", "deltaY": -8, "waitForWorker": True},
             {"assertBounds": {"label": "Item 100", "y": 576}}]
    result = run(preview, '{"command":"measure"}', input=(json.dumps(steps)+"\n").encode(), stdout=subprocess.PIPE)
    ready, samples, done = map(json.loads, result.stdout.splitlines())
    assert done["done"] and ready["readyMs"] >= 0
    assert len(samples) == len(steps) and samples[1]["workerStalled"] is True, samples
for suite in ("host-api", "web-pressure", "web-idle", "host-studio", "host-listeners"):
    run(py, f"tools/{suite}.py", cli)

print("Frozen Web API acceptance passed")
