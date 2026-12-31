"""Frozen Web API gate. Run without --core for desktop and application acceptance."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--core", action="store_true", help="CI checks without a desktop")
parser.add_argument("--tsc-js", type=Path, help="Path to TypeScript lib/tsc.js if tsc is not on PATH")
parser.add_argument("--cli", type=Path, help="Use a prebuilt matching CLI")
parser.add_argument("--event-results", type=Path, help="Compare completed desktop event reports with the reviewed archive")
args = parser.parse_args()
if not __debug__:
    raise SystemExit("Acceptance requires Python assertions")
os.environ.pop("PYTHONOPTIMIZE", None)
os.environ["PYTHONUTF8"] = "1"
os.environ["RUVUE_DEV_ROOT"] = str(ROOT)
py = sys.executable


def run(*cmd, **kwargs):
    print("+", *cmd, flush=True)
    start = time.monotonic()
    try:
        return subprocess.run(cmd, check=True, timeout=3600, **kwargs)
    except subprocess.CalledProcessError as error:
        if error.stdout:
            print(error.stdout.decode("utf8", errors="replace")[-3000:], file=sys.stderr)
        raise
    finally:
        print("Elapsed", round(time.monotonic() - start, 3), "s", *cmd[:2], flush=True)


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
    # Window scope, Event legacy members, 2D matrix projections and ImageData overload.
    "ruvue": "170a392e25e59f6f6aa446a763d22e7c1b6c093aee8b35bf4d9c0f5173d445a8",
    "dispatch": "64f22892a23ad3fdba1c9b64ea6c24ab427d50e8d2ac94f5ac93a8eb737c1a69",
    "events": "f44447f548405bd52614fc4c160f42de7dfe751518fd3772970ba9f6756dab33",
}.items():
    surface = Path(f"types/{name}.d.ts").read_text(encoding="utf8").encode()
    if hashlib.sha256(surface).hexdigest() != digest:
        raise SystemExit(f"Public declaration drift in {name}.d.ts from the frozen contract. Review before changing the contract.")
if args.cli:
    cli = args.cli.resolve()
else:
    run("cargo", "build", "--locked", "-p", "ruvue-cli")
    cli = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")

run(py, "-B", "tools/events/test_regression_delta.py")
run(py, "-B", "tools/wpt/test_gates.py")
if args.event_results:
    run(py, "-B", "tools/events/regression_delta.py", "tools/events/retained/desktop-943.json", args.event_results)
run(py, "-B", "tools/ruvis-inventory.py")
run(py, "tools/web-no-poll.py")
run(py, "tools/docs.py", cli, "--check")
run("node", "--expose-gc", "tools/web-bindings.cjs", cli)
tsc = ["node", args.tsc_js] if args.tsc_js else [shutil.which("tsc") or "tsc"]
run(*tsc, "--strict", "--noEmit", "--target", "ES2022", "tools/web-api-contract.ts")
run(py, "tools/events/field_types.py", args.tsc_js or "-", cli)
if args.core or os.getenv("RUVUE_PART") != "web" or not os.getenv("GITHUB_ACTIONS"):
    from web_workspace import check
    check(run)
run(py, "-B", "tools/events/test_dispatch_matrix.py")
run(py, "-B", "tools/events/retired_forms.py", cli)
if args.core:
    print("Core checks passed. Desktop acceptance not run.")
    sys.exit(0)
if not os.getenv("RUVIS_PATH") and os.getenv("RUVUE_VERIFY_REGISTRY") != "1":
    raise SystemExit("Set RUVIS_PATH to the raw-input checkout for desktop tests")
renderer = "crates.io" if os.getenv("RUVUE_VERIFY_REGISTRY") == "1" else os.environ["RUVIS_PATH"]
# Use the same DOM library as the field checks, including global tsc installations.
if args.tsc_js:
    typescript = args.tsc_js.resolve().parents[1]
else:
    files = run(*tsc, "--project", "target/event-matrix/tsconfig.fields.json",
                "--listFilesOnly", stdout=subprocess.PIPE).stdout.decode("utf8").splitlines()
    typescript = next(Path(f).parents[1] for f in files if Path(f).name == "lib.dom.d.ts")
run(py, "-B", "tools/events/delivery.py", cli, typescript, "--extended")
run(py, "-B", "tools/events/retired_forms.py", cli, "--renderer", renderer)
run(py, "tools/events/matrix.py", cli, renderer, "--require-parity",
    "--case", "CommonClick", "--case", "DocumentWheel", "--case", "PassiveDefaults",
    "--case", "SyncDispatch", "--case", "SyncImplicit", "--case", "SyncGuard", "--case", "SyncHelper", "--case", "SyncRemount",
    "--case", "NestedDispatch", "--case", "EventBus", "--case", "Wrapper", "--case", "LocalTargets",
    "--case", "Keyboard", "--case", "GlobalPhase", "--case", "CustomOrder", "--case", "Rebind",
    "--case", "RebindDynamic", "--case", "RebindOnce", "--case", "RebindDialog",
    "--case", "CurrentClick", "--case", "ActiveClick", "--case", "TargetClick", "--case", "TagKeyClick",
    "--case", "CompositionKeys", "--case", "CompositionCancel", "--case", "Form")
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

# Reuse the existing affected-web and full desktop jobs. Both engines
# execute the same pinned inputs. A failed fetch or digest mismatch fails CI.
if os.getenv("GITHUB_ACTIONS") == "true":
    browser = os.getenv("RUVUE_BROWSER") or str(Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe")
    run(py, "-B", "tools/wpt/css-reftest.py", cli, "--browser", browser)
    # Offline frame capture is debug-only. The desktop job verifies both
    # shared binaries against the producer manifest before running this script.
    capture_cli = (Path("target/shared/debug/ruvue.exe").resolve(strict=True)
                   if os.getenv("RUVUE_PART") == "web" else cli)
    for engine in ("v8", "quickjs"):
        run(py, "-B", "tools/wpt/probe.py", capture_cli, "--engine", engine, "--rounds", "3", "--fetch")

    extended = os.getenv("GITHUB_EVENT_NAME") in ("schedule", "workflow_dispatch") or os.getenv("GITHUB_REF","").startswith("refs/tags/v")
    run(py, "-B", "tools/wpt/performance.py", capture_cli, *(["--extended"] if extended else []))

print("Frozen Web API acceptance passed")
