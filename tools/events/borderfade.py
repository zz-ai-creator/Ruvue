"""Verify shorthand border endpoints, interpolation and transitionend in both Rust hosts."""
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image

if not __debug__:
    raise RuntimeError("Assertions required")

cli, renderer = (Path(arg).resolve() for arg in sys.argv[1:])
here = Path(__file__).resolve().parent
root = here.parents[1]
out = root / "target/event-matrix"
out.mkdir(exist_ok=True)
for mode, flags in (("rust-view", []), ("static-rust", ["--release"])):
    scenario = json.loads((here / "borderfade.json").read_bytes())
    for step in scenario:
        if "screenshot" in step:
            step["screenshot"] = str(out / (mode + "-" + Path(step["screenshot"]).name))
    path = out / f"border-{mode}.json"
    path.write_text(json.dumps(scenario), encoding="utf-8")
    result = subprocess.run([cli, "test", here / "BorderFade.rv", "--engine", "native",
                             "--scenario", path, "--motion", "no-preference",
                             "--ruvis-path", renderer, "--json", *flags], cwd=root,
                            stdout=subprocess.PIPE, check=True)
    (out / f"border-{mode}.result.json").write_bytes(result.stdout)
    assert json.loads(result.stdout)["execution"] == mode
    pixels = [Image.open(s["screenshot"]).convert("RGB").getpixel((44, 2))
              for s in scenario if "screenshot" in s]
    assert pixels == [(127,)*3, (255,)*3, (127,)*3, (0,)*3], (mode, pixels)
    print(mode, pixels, flush=True)
