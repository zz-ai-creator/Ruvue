"""Compare checkbox paint independently of the accessible role."""
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops

if not __debug__:
    raise RuntimeError("Assertions required")

cli, renderer = (Path(arg).resolve() for arg in sys.argv[1:])
view = Path(__file__).with_name("NativeIndicator.rv")
out = view.resolve().parents[2] / "target/event-matrix/indicator"
out.mkdir(parents=True, exist_ok=True)
for scale in (1, 1.25, 2):
    scenario = out / f"{scale}.json"
    steps = []
    for checked in (False, True):
        if checked:
            steps.append({"click": "Toggle"})
        for label, role in (("Native", "Checkbox"), ("Switch", "Switch"), ("Plain", "Switch")):
            steps.append({"assertSemantics": dict(label=label, role=role, checked=checked)})
        steps.append({"screenshot": str(out / f"{scale}-{checked}.png")})
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    with (out / f"{scale}.result.json").open("wb") as stream:
        subprocess.run([cli, "test", view, "--scenario", scenario, "--engine", "native",
                        "--ruvis-path", renderer, "--scale", str(scale), "--json"],
                       stdout=stream, check=True)
    states = []
    for checked in (False, True):
        image = Image.open(out / f"{scale}-{checked}.png").convert("RGB")
        assert image.size == (160 * scale, 80 * scale)
        a, b, c = [image.crop(tuple(round(z * scale) for z in (x, 16, x+16, 32)))
                   for x in (16, 56, 96)]
        assert ImageChops.difference(a, b).getbbox() is None
        assert a.getcolors(1) is None and c.getcolors(1) is not None
        states.append(a)
    assert ImageChops.difference(*states).getbbox() is not None
    print(scale, "both states identical across roles")
