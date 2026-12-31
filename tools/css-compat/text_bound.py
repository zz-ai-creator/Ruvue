"""Check inline background replacement, clear, !important and glyph paint."""
from pathlib import Path
import json
import sys

from PIL import Image, ImageChops
from native_hosts import NativeHosts


def prepare(browser, out, options):
    (out / "App.rv").write_text("""<script lang="rust">struct State {color:String} fn init()->State {State{color:"#ff0000".into()}} impl State {fn clearFill(&mut self){self.color="transparent".into();} fn paint(&mut self){self.color="#008000".into();}}</script>
<template><window width="320px" height="240px">
<div class="stage">
<text :style="{background:color}">Ink</text>
<text class="base" :style="{background:color}">Ink</text>
<text class="fixed" :style="{background:color}">Ink</text>
<button @click="clearFill()">Clear</button>
<button @click="paint()">Paint</button>
</div></window></template>
<style>
body {margin:0}
.stage {display:flex;flex-direction:column;background:white}
text {height:40px;width:200px;color:black}
.base {background:blue}
.fixed {background:blue!important}
button {width:120px;height:40px}
</style>""", encoding="utf8")

    if "--clipped" in options:
        source = out / "App.rv"
        source.write_text(source.read_text(encoding="utf8").replace("text {height:", "text {overflow:clip;height:"), encoding="utf8")
    steps=[]
    frames=[]
    for index,label in enumerate((None,"Clear","Paint","Clear")):
        if label:
            steps.append({"click":label})
        path=out / f"frame-{index}.png"
        path.unlink(missing_ok=True)
        frames.append(path)
        steps.append({"screenshot":str(path)})

    def verify(mode):
        for path,color in zip(frames,[(255,0,0),(255,255,255),(0,128,0),(255,255,255)]):
            frame=Image.open(path).convert("RGB")
            assert frame.getpixel((220,20))==(255,255,255)
            for y,expected in [(0,color),(40,color),(80,(0,0,255))]:
                actual=frame.getpixel((150,y+20))
                assert actual==expected,(path,y,actual,expected)
                assert any(frame.getpixel((x,j))==(0,0,0) for j in range(y,y+40) for x in range(80))
            assert ImageChops.difference(frame.crop((0,0,200,40)),frame.crop((0,40,200,80))).getbbox() is None
        print(mode,"text background overrides and reset passed")

    return steps, verify


if __name__ == "__main__":
    clipped = "--clipped" in sys.argv
    out = Path(__file__).resolve().parents[2] / ("target/css-text-bound-clipped" if clipped else "target/css-text-bound")
    out.mkdir(exist_ok=True, parents=True)
    steps, verify = prepare(None, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        result=hosts.run(Path(sys.argv[1]).resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1400])
        verify(mode)
