"""Check script host input, drawing and motion on the native renderer."""
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image

cli = Path(sys.argv[1]).resolve()
root = Path(__file__).resolve().parents[1] / "examples/host-api"


def run(entry, engine, steps, scale=1, motion="no-preference"):
    scenario = folder / "steps.json"
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run([cli, "test", entry, "--engine", engine, "--scale", str(scale),
                             "--motion", motion, "--scenario", scenario, "--json"],
                            capture_output=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout[-1200:] + result.stderr[-1200:])
    data = json.loads(result.stdout)
    assert data["ok"] and data["requiresVm"] == (engine != "native")
    assert len(data["steps"]) == len(steps) and all(x["ok"] for x in data["steps"])
    print(entry.name, engine, scale, motion, len(steps), flush=True)


def check_pixels(scale):
    start = None
    for stage, dx, rgb in [
        ("start", 0, (255, 102, 0)), ("mid", 10, (255, 140, 64)),
        ("paused", 10, (255, 140, 64)), ("end", 20, (255, 178, 127)),
        ("cancel", 0, (255, 102, 0))
    ]:
        with Image.open(folder / (stage + ".png")) as image:
            im = image.convert("RGB")
        colors = dict((c, n) for n, c in im.getcolors(im.width * im.height))
        assert colors.get((15, 90, 212)) == 6000 * scale**2, stage
        assert colors.get(rgb) == 1152 * scale**2, (stage, colors.get(rgb))
        left = min(x for x in range(im.width) for y in range(im.height) if im.getpixel((x,y)) == rgb)
        if start is None:
            start = left
        assert left - start == dx * scale, (stage, left, start)


with TemporaryDirectory() as tmp:
    folder = Path(tmp)
    resources = json.loads((root / "resources.json").read_text())
    run(root / "Resources.rv", "native", resources * 100)
    for language, engine in [("rust", "native"), ("ts", "quickjs"), ("js", "quickjs"),
                             ("ts", "v8"), ("js", "v8")]:
        def source(name):
            path = root / (name + ".rv")
            if language != "js":
                return path
            copy = folder / path.name
            copy.write_text(path.read_text(encoding="utf-8").replace('lang="ts"', 'lang="js"'),
                            encoding="utf-8")
            return copy

        entry = source("Studio" if language == "rust" else "StudioScript")
        normal = json.loads((root / "studio.json").read_text())
        steps = []
        captures = {1:"start", 4:"mid", 6:"paused", 10:"end", 12:"cancel"}
        for i, step in enumerate(normal, 1):
            steps.append(step)
            if i in captures:
                steps.append({"screenshot": str(folder / (captures[i] + ".png"))})
        for scale in (1, 2):
            run(entry, engine, steps, scale)
            check_pixels(scale)
        reduced = json.loads(json.dumps(normal).replace("/10/0.75/", "/20/0.5/"))
        run(entry, engine, reduced, motion="reduce")
        if language != "rust":
            run(source("Input"), engine, json.loads((root / "input.json").read_text()))
