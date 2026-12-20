"""Build an independent official Tailwind fixture and exercise both native hosts."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parent
out = root.parents[1] / "target/css-states"
out.mkdir(exist_ok=True, parents=True)
sheet = out / "library.css"
subprocess.run(["node", "node_modules/@tailwindcss/cli/dist/index.mjs", "-i", "states.css",
                "-o", sheet], cwd=root, check=True)
assert hashlib.sha256(sheet.read_bytes()).hexdigest() == (
    "48abc453841aa196fb5ecbf008fc5992b6c596fd5b30ab46d58bc85fc8d95bfa")
shutil.copyfile(root / "States.rv", out / "App.rv")


def bounds(label, width, height):
    return {"assertBounds": dict(label=label, width=width, height=height, tolerance=0)}


steps = [bounds("Action", 160, 48), {"key": "Tab"}, {"assertFocused": "Ready"},
         bounds("Action", 160, 64), {"key": "Tab"}, {"assertFocused": "Action"},
         bounds("Action", 160, 64), {"key": "Tab"}, {"assertFocused": "Exit"},
         bounds("Action", 160, 48), bounds("Exit", 112, 32),
         # The named activation goes through keyboard focus. Use pointer events
         # separately to exercise the actual input modality transition.
         {"click": "Ready"}, {"assertFocused":"Ready"}, bounds("Action", 192, 64),
         {"click": "Ready"}, bounds("Action", 160, 64),
         {"pointerDown":[350,200]}, {"pointerUp":[350,200]}, bounds("Action",160,48)]
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
for mode in ("required", "off"):
    run = subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:2200])
    print(mode, "Tailwind focus-visible, has-focus-visible, has-checked and rollback passed")
