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


# Unmodified WHATWG URL vectors from web-platform-tests/wpt at
# 52f566c6b35484e59055aabe7ec7314bc90188a1, url/resources (BSD-3-Clause).
for filename, digest in {
    "urltestdata.json": "3a3b289969b327a7801c62cc05001a441bb4b8acd64ef33c4b8b761f04640af3",
    "setters_tests.json": "662918385b1998218f8bf3df324662bb61d3efa1d74f65b4777579f410126972",
}.items():
    if hashlib.sha256((ROOT / "crates/ruvue-web/tests/wpt" / filename).read_bytes()).hexdigest() != digest:
        raise SystemExit(f"Unexpected URL test data: {filename}")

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

if args.cli:
    cli = args.cli.resolve()
else:
    run("cargo", "build", "--locked", "-p", "ruvue-cli")
    cli = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")

run(py, "-B", "tools/api_lite_report.py", "--check")
run(py, "-B", "tools/events/test_regression_delta.py")
run(py, "-B", "tools/wpt/test_gates.py")
if args.event_results:
    run(py, "-B", "tools/events/regression_delta.py", "tools/events/retained/desktop-943.json", args.event_results)
run(py, "-B", "tools/ruvis-inventory.py")
run(py, "tools/web-no-poll.py")
run(py, "tools/docs.py", cli, "--check")
contracts = json.loads(run(cli, "api", "--json", stdout=subprocess.PIPE).stdout)["contracts"]
fields = ("kind", "name", "owner", "rust", "timing", "level")
surface = {k: [entry[field] for field in fields] for k, entry in contracts.items()}
payload = json.dumps(surface, sort_keys=True, separators=(",", ":")).encode()
if hashlib.sha256(payload).hexdigest() != "1c24a08d3fe879c3461a83abd7d7a2debdb7306f7b7599ae7f21764a76bb3705":
    raise SystemExit("Native API contract drift. Review signatures, support and timing before updating.")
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
run(py, "-B", "tools/events/resource_identity.py", cli, renderer)
run(py, "-B", "tools/events/document_fonts.py", cli, renderer)
run(py, "-B", "tools/events/font_faces.py", cli, renderer)
run(py, "-B", "tools/events/delivery.py", cli, "--extended")
run(py, "-B", "tools/events/retired_forms.py", cli, "--renderer", renderer)
run(py, "tools/events/matrix.py", cli, renderer, "--require-parity",
    "--case", "ReactiveStyle", "--case", "CommonClick", "--case", "DocumentWheel",
    "--case", "SyncDispatch", "--case", "SyncImplicit", "--case", "SyncGuard", "--case", "SyncHelper", "--case", "SyncRemount",
    "--case", "NestedDispatch",
    "--case", "Keyboard",
    "--case", "RebindOnce", "--case", "RebindDialog",
    "--case", "CurrentClick", "--case", "ActiveClick", "--case", "TargetClick", "--case", "TagKeyClick",
    "--case", "CompositionKeys", "--case", "CompositionCancel", "--case", "Form")
# Exercise the generated preview's one-shot worker-start notification.
tree = run(cli, "tree", "tools/performance/App.rv", "--json",
           env=dict(os.environ,RUVUE_DEV_HOST="off"), stdout=subprocess.PIPE)
preview = json.loads(tree.stdout)["executable"]
steps = [{"wheel": {"at": [400, 300], "deltaY": 2632}},
         {"clickAndScroll": "Row 100", "deltaY": -8, "waitForWorker": True},
         {"assertBounds": {"label": "Item 100", "y": 576}}]
emitted = run(cli, "emit", "tools/performance/App.rv", "--json", stdout=subprocess.PIPE)
view = json.loads(emitted.stdout)["view"]
view["mode"] = "inspect"
result = run(preview, '{"command":"measure"}', env=dict(os.environ, RUVUE_VIEW_WATCH="1"),
             input=(json.dumps(view)+"\n"+json.dumps(steps)+"\n").encode(), stdout=subprocess.PIPE)
ready, samples, done = map(json.loads, result.stdout.splitlines())
assert done["done"] and ready["readyMs"] >= 0
assert len(samples) == len(steps) and samples[1]["workerStalled"] is True, samples
for suite in ("host-api", "web-pressure", "web-idle", "host-studio", "host-listeners"):
    run(py, f"tools/{suite}.py", cli)

if os.getenv("GITHUB_ACTIONS") == "true":
    browser = os.getenv("RUVUE_BROWSER") or str(Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe")
    run(py, "-B", "tools/wpt/css-reftest.py", cli, "--browser", browser)
    # Offline frame capture is debug-only. The desktop job verifies both
    # shared binaries against the producer manifest before running this script.
    capture_cli = (Path("target/shared/debug/ruvue.exe").resolve(strict=True)
                   if os.getenv("RUVUE_PART") == "web" else cli)
    extended = os.getenv("GITHUB_EVENT_NAME") in ("schedule", "workflow_dispatch") or os.getenv("GITHUB_REF","").startswith("refs/tags/v")
    run(py, "-B", "tools/wpt/performance.py", capture_cli, *(["--extended"] if extended else []))

print("Frozen Web API acceptance passed")
