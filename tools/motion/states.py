"""End-to-end CSS lifecycle, delay, interruption, composition and pause checks."""
from pathlib import Path
import json
import os
import sys
import subprocess
from PIL import Image

os.chdir(Path(__file__).resolve().parents[2])
out = Path("target/motion-states").resolve()
out.mkdir(exist_ok=True, parents=True)
entry = out / "App.rv"
entry.write_text("""<script lang="rust">
#[derive(Default)]
struct State { on: bool, extra: bool, stop: bool, hidden: bool }
impl State {
    fn toggle(&mut self) { self.on = !self.on; }
    fn more(&mut self) { self.extra = !self.extra; }
    fn hold(&mut self) { self.stop = !self.stop; }
    fn hide(&mut self) { self.hidden = !self.hidden; }
}
</script>
<template><window width="320px" height="340px" class="stage">
<div class="bar t" :class="{ on: on, extra: extra }"/>
<div class="bar a" :class="{ stop: stop }"/>
<div class="bar b" :class="{ stop: stop }"/>
<div class="bar c" v-if="!hidden"/>
<button aria-label="Toggle" @click="toggle">Toggle</button>
<button aria-label="More" @click="more">More</button>
<button aria-label="Hold" @click="hold">Hold</button>
<button aria-label="Hide" @click="hide">Hide</button>
</window></template>
<style>
.stage {display:flex;flex-direction:column;gap:10px;background:#fff}
.bar {width:20px;height:20px;background:#000}
.t {translate:0px;transition:all 1s linear, translate 200ms linear}
.on {translate:100px}
.extra {translate:200px}
.a {animation: move 1s linear infinite}
.b {animation: move 1s linear infinite, top 100ms linear 50ms}
.stop {animation-play-state:paused}
.c {animation:move 1s cubic-bezier(0.33,0,0.67,1) both}
@keyframes move { from { translate:0px } to { translate:100px } }
@keyframes top { from {translate:150px} to {translate:200px} }
@media (prefers-reduced-motion: reduce) { .t {transition-duration:0.01ms} }
</style>""")
for mode in ("no-preference", "reduce"):
    steps = []
    expected = {}
    def capture(ms, values):
        if ms:
            steps.append({"advanceMs": ms})
        name = str(out / f"{mode}-{len(expected)}.png")
        steps.append({"screenshot": name})
        expected[name] = values
    def click(name):
        steps.append({"click":name})
    capture(0,[0,0,0,0])
    click("Toggle")
    capture(0,[0,0,0,0])
    capture(80,[40,8,165])
    click("Toggle")
    capture(40,[20,12,185])
    click("Toggle")
    capture(40,[40,16,16])
    click("More")
    click("Hold")
    capture(100,[120,16,16])
    click("Hold")
    capture(100,[200,26,26])
    click("Hide")
    capture(500,[200,76,76])
    click("Hide")
    capture(0,[200,76,76,0])
    capture(500,[200,26,26,50])
    scenario = out / (mode+".json")
    scenario.write_text(json.dumps(steps))
    result = subprocess.run([sys.argv[1],"test",entry,"--scenario",scenario,"--motion",mode,"--json"],capture_output=True)
    (out / (mode+"-host.json")).write_bytes(result.stdout)
    if result.returncode:
        raise RuntimeError(result.stdout[:1000])
    for i,(path, values) in enumerate(expected.items()):
        if mode=="reduce":
            values[0]=[0,0,100,0,100,200,200,200,200,200][i]
        img = Image.open(path).convert("RGB")
        actual = [next((x for x in range(300) if img.getpixel((x,10+j*30))==(0,0,0)),None) for j in range(len(values))]
        assert actual==values, (mode,i,actual,values)
    print(mode, len(expected), "passed")
