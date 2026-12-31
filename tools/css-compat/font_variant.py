"""Compare inherited variant shorthand to direct OpenType shaping with a negative control."""
import sys
from pathlib import Path
from PIL import Image, ImageChops
from native_hosts import NativeHosts

import json

def prepare(browser, out, options):
    (out / "App.rv").write_text("""<template><window width="360px" height="240px">
<div class="stage">
<text class="variant">111111 08088</text>
<text class="feature">111111 08088</text>
<text class="reset">111111 08088</text>
<text class="plain">111111 08088</text>
</div></window></template>
<script lang="rust">type State=bool;</script>
<style>
.stage {display:flex;flex-direction:column;width:360px;height:240px;background:white;
        font-family:"Segoe UI",system-ui;font-size:32px;font-variant:proportional-nums}
text {width:360px;height:60px;color:black}
.variant {font-variant:inherit}
.feature {font-variant:normal;font-feature-settings:"pnum" 1}
.reset {font-variant:initial}
.plain {font-variant-numeric:normal}
</style>""", encoding="utf8")
    path = out / "actual.png"
    steps = [{"screenshot": str(path)}]

    def verify(mode):
        image = Image.open(path).convert("RGB")
        image.save(out / f"{mode}.png")
        variant, feature, reset, plain = [image.crop((0,y,360,y+60)) for y in range(0,240,60)]
        assert ImageChops.difference(feature,plain).getbbox(), "Font must provide a distinguishable pnum feature"
        assert not ImageChops.difference(variant,feature).getbbox(), "Shorthand does not match direct shaping"
        assert not ImageChops.difference(reset,plain).getbbox(), "Initial variant did not reset"
        print(mode,"OpenType pnum, inheritance and reset passed")

    return steps, verify


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "target/css-font-variant"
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
