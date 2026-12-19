"""Independent transform reset after :active, on both renderer contracts."""
import json
import os
from pathlib import Path
import subprocess
import sys
from PIL import Image

out = Path(__file__).resolve().parents[2] / "target/motion-release"
out.mkdir(exist_ok=True, parents=True)
(out / "App.rv").write_text("""<script lang="rust">
type State = ();
</script>
<template><window width="160px" height="100px"><button aria-label="Test">Test</button></window></template>
<style>
window { padding: 12px; background: white; }
button { width: 100px; height: 40px; background: red; border: none; transition: opacity 100ms; }
button:active { translate: 0 4px; }
</style>""")
steps = []
for state, action in [("before", "pointerMove"), ("down", "pointerDown"), ("after", "pointerUp")]:
    steps += [{action: [32, 30]}, {"screenshot": str(out / f"{state}.png")}]
steps += [{"advanceMs": 1000}, {"screenshot": str(out / "settled.png")}]
(out / "steps.json").write_text(json.dumps(steps))
(out / "Static.rv").write_text((out / "App.rv").read_text().split("</script>", 1)[1])
executables = set()
for mode, entry in [("required", "App.rv"), ("off", "Static.rv")]:
    run = subprocess.run([Path(sys.argv[1]).resolve(), "test", entry, "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:1000])
    report = json.loads(run.stdout)
    assert report["requiresVm"] is False
    executables.add(report["executable"])
    images = [Image.open(out / f"{name}.png").convert("RGB") for name in ("before","down","after","settled")]
    edges = [next(y for y in range(im.height) if im.getpixel((32,y)) == (255,0,0)) for im in images]
    assert edges == [edges[0], edges[0]+4, edges[0], edges[0]], edges
    assert all(im.tobytes() == images[0].tobytes() for im in images[2:])
    print(mode, edges)
assert len(executables) == 2, executables
