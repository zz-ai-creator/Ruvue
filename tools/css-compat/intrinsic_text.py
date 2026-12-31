"""Compare text shrink-to-fit with a natural reference in the same font engine."""
import json
from pathlib import Path
import sys

from PIL import Image, ImageChops
from native_hosts import NativeHosts


def prepare(browser, out, options):
    (out / "App.rv").write_text("""<template>
<window width="320px" height="180px">
<div class="stage">
<div class="row"><text class="fit">Measure</text></div>
<div class="row natural"><text>Measure</text></div>
<div class="row"><text class="full">Measure</text></div>
<div class="block"><div class="space"></div></div>
</div></window></template>
<script lang="rust">type State=bool;</script>
<style>
body {margin:0}
.stage {display:flex;flex-direction:column;width:320px;height:180px;background:white}
.row {display:flex;flex-direction:column;width:240px;height:40px;align-items:stretch}
.natural {align-items:flex-start}
text {font-family:Arial;font-size:16px;box-sizing:border-box;height:32px;color:black;border-bottom:3px solid #204060}
.fit {width:fit-content}
.full {width:stretch}
.block {display:block;width:240px;height:48px}
.space {background:#204060;height:stretch;width:stretch;margin:0 8px}
</style>""", encoding="utf8")
    path = out / "actual.png"
    steps = [{"screenshot": str(path)}]

    def verify(mode):
        frame = Image.open(path).convert("RGB")
        def occupied(y):
            return [x for x in range(frame.width) if frame.getpixel((x,y)) == (32,64,96)]
        widths = [len(occupied(y)) for y in (30,70,110)]
        print(mode, widths)
        assert 0 < widths[0] == widths[1] < widths[2] == 240
        assert ImageChops.difference(frame.crop((0,0,240,32)),frame.crop((0,40,240,72))).getbbox() is None
        assert all(occupied(y)==list(range(8,232)) for y in range(120,168))
        assert not occupied(168)

    return steps, verify


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "target/css-intrinsic-text"
    out.mkdir(exist_ok=True, parents=True)
    steps, verify = prepare(None, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        result = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1600])
        verify(mode)
