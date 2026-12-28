"""Check the final transition cascade, including measured lengths and longhands."""
import json
from playwright.sync_api import sync_playwright
from pathlib import Path
import subprocess
import sys
from PIL import Image

root = Path(__file__).resolve().parents[2]
out = root / "target/motion-transitions"
out.mkdir(exist_ok=True, parents=True)
(out / "App.rv").write_text("""<script lang="rust">
#[derive(Default)]
struct State { on: bool }
impl State {
    fn toggle(&mut self) { self.on = !self.on; }
}
</script>
<template>
  <window width="200px" height="180px">
    <div class="bar first" :class="{ active: on }"/>
    <div class="bar second" :class="{ active: on }"/>
    <div class="bar third" :class="{ active: on }"/>
    <button @click="toggle()" aria-label="Toggle">Toggle</button>
  </window>
</template>
<style>
window { display:flex; flex-direction:column; background:white; }
.bar { width: 20px; height:20px; background:black; }
.first { transition:width 200ms linear; transition-duration:1s; }
.second { transition-property:width; transition-duration:1s; transition-timing-function:linear; }
.third { transition:width 200ms linear; transition-property:none; }
.active { width:120px; }
</style>""")
times = [0, 200, 500, 1000]
css = (out / "App.rv").read_text().split("<style>")[1].split("</style>")[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 200, "height": 180})
    page.set_content(f"<style>{css}</style><window>" + "".join(
        f'<div class="bar {name}"></div>' for name in ["first", "second", "third"]
    ) + "</window>")
    reference = page.evaluate("""async times => {
        const bars = Array.from(document.querySelectorAll('.bar'))
        const widths = () => bars.map(b => b.getBoundingClientRect().width)
        widths()
        bars.forEach(b => b.classList.add('active'))
        const tracks = document.getAnimations()
        if (tracks.length !== 2) throw Error("Expected two transitions")
        await Promise.all(tracks.map(async a => { a.pause(); await a.ready }))
        return times.map(t => {
            tracks.forEach(a => a.currentTime = t)
            return widths()
        })
    }""", times)
    browser.close()

steps = [{"click":"Toggle"}]
previous = 0
for n in times:
    if n:
        steps.append({"advanceMs": n - previous})
        previous = n
    steps.append({"screenshot":str(out / f"{n}.png")})
(out / "steps.json").write_text(json.dumps(steps))
job = subprocess.run([Path(sys.argv[1]).resolve(), "test","App.rv","--scenario","steps.json","--json"],
                     cwd=out, capture_output=True)
if job.returncode:
    raise RuntimeError((job.stdout+job.stderr)[:800])
actual = []
for n in times:
    im=Image.open(out / f"{n}.png").convert("RGB")
    actual.append([sum(im.getpixel((x,y)) == (0,0,0) for x in range(200)) for y in [10,30,50]])
print(actual)
assert actual == reference == [[20,20,120],[40,40,120],[70,70,120],[120,120,120]]
