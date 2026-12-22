"""Verify synchronous visual bounds, frame scheduling and CSS transitions."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
cli, renderer = (Path(arg).resolve() for arg in sys.argv[1:])
out = ROOT / "target/event-matrix"
out.mkdir(exist_ok=True, parents=True)
folder = Path(tempfile.mkdtemp(dir=out, prefix="frame-"))
print(folder, flush=True)


def check(host, motion):
    stem = f"{host}-{motion}"
    steps = [{"click": "Move"}]
    paths = []
    for duration in [0, 16, 50, 300]:
        if duration:
            steps.append({"advanceMs": duration})
        path = folder / f"{stem}-{duration}.png"
        paths.append(path)
        steps.append({"screenshot": path.as_posix()})
    steps.append({"assertVisible": "Frame translateX(-120px) scaleX(0.6)"})
    scenario = folder / f"{stem}.json"
    scenario.write_text(json.dumps(steps), encoding="utf8")
    flags = ["--release"] if host == "static-rust" else []
    cmd = [cli, "test", HERE / "FrameTransform.rv", "--scenario", scenario,
           "--ruvis-path", renderer, "--motion", motion, "--json", *flags]
    trace = folder / f"{stem}.trace.json"
    with trace.open("wb") as stream:
        subprocess.run(cmd, cwd=ROOT, stdout=stream, check=True)
    result = json.loads(trace.read_bytes())
    assert result["execution"] == host and not result["requiresVm"]
    assert result["ok"] and len(result["steps"]) == len(steps)
    bounds = []
    for path in paths:
        with Image.open(path) as image:
            rgb = image.convert("RGB")
            xs = [x for x in range(rgb.width) if rgb.getpixel((x, 78)) == (18, 58, 188)]
            assert xs and xs == list(range(min(xs), max(xs)+1)), path
            bounds.append((min(xs), max(xs)+1))
    print(stem, bounds, flush=True)
    assert bounds[-1] == (140, 240)
    if motion == "reduce":
        assert bounds == [bounds[-1]] * 4
    else:
        assert bounds[0] == (20, 80)
        for a, b in zip(bounds, bounds[1:]):
            assert a[0] < b[0] and a[1] < b[1]


for mode in ("rust-view", "static-rust"):
    for preference in ("no-preference", "reduce"):
        check(mode, preference)
