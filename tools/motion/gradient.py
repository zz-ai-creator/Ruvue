"""Exercise CSS image switching on both sides of an eased midpoint."""
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

out = Path(__file__).resolve().parents[2] / "target/motion-gradient"
out.mkdir(parents=True, exist_ok=True)
css = """
.stage {display:flex;flex-direction:column;background:white;}
.bar, .plain {width:96px;height:32px;}
.bar {background-image:linear-gradient(to right,#ff0000 0%,#00ff00 50%,#0000ff 100%);}
@keyframes change {
  to {background-image:linear-gradient(to right,#0000ff 0%,#00ff00 50%,#ff0000 100%);}
}
@keyframes explicit {
  from {background-image:linear-gradient(to right,#ff0000 0%,#00ff00 50%,#0000ff 100%);}
  to {background-image:linear-gradient(to right,#0000ff 0%,#00ff00 50%,#ff0000 100%);}
}
.plain {animation:explicit 1s linear both;}
.linear {animation:change 1s linear both;}
.reverse {animation:change 1s linear reverse both;}
.slow {animation:change 1s ease-in both;}
.toggle {transition:all 1s linear;}
.toggle.on {background-image:linear-gradient(to right,#0000ff 0%,#00ff00 50%,#ff0000 100%);}
"""
entry = """<script lang="rust">
#[derive(Default)]
struct State { on: bool }
impl State { fn toggle(&mut self) { self.on = !self.on; } }
</script>
<template>
  <window class="stage" width="240px" height="200px">
    <div class="bar linear"/>
    <div class="bar reverse"/>
    <div class="bar slow"/>
    <div class="bar toggle" :class="{ on: on }"/>
    <div class="plain"/>
    <button aria-label="Toggle" @click="toggle()">Toggle</button>
  </window>
</template>
<style>""" + css + "</style>"
(out / "App.rv").write_text(entry)
times = [0, 499, 500, 501, 750, 1000]
steps = [{"click": "Toggle"}]
last = 0
for ms in times:
    if ms:
        steps.append({"advanceMs": ms - last})
    steps.append({"screenshot": str(out / f"{ms}.png")})
    last = ms
(out / "steps.json").write_text(json.dumps(steps))
subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json"],
               cwd=out, check=True)

def flags(file):
    with Image.open(file) as image:
        samples = [image.getpixel((8, 16 + i * 32)) for i in range(5)]
        assert all(r != b for r, g, b, *_ in samples)
        return [r < b for r, g, b, *_ in samples]


failures = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 240, "height": 200})
    page.set_content("<style>body{margin:0}" + css + "</style><main class=stage>" +
                     "".join(f'<div class="bar {k}"></div>' for k in
                             ("linear", "reverse", "slow", "toggle")) + '<div class="plain"></div></main>')
    page.evaluate("""async () => {
        document.body.offsetWidth
        document.querySelector(".toggle").classList.add("on")
        const tracks = document.getAnimations()
        if (tracks.length !== 4) throw Error("Discrete transition started")
        await Promise.all(tracks.map(async a => { a.pause(); await a.ready }))
    }""")
    for ms in times:
        page.evaluate("t => document.getAnimations().forEach(a => a.currentTime = t)", ms)
        path = out / f"{ms}-chrome.png"
        frames = [page.screenshot() for _ in range(5)]
        assert len(set(frames)) == 1
        path.write_bytes(frames[0])
        actual, expected = flags(out / f"{ms}.png"), flags(path)
        print(ms, actual, expected)
        assert actual == expected
        area = (0, 0, 96, 160)
        with Image.open(out / f"{ms}.png") as native, Image.open(path) as chrome:
            diff = ImageChops.difference(native.convert("RGB").crop(area), chrome.convert("RGB").crop(area))
            if diff.getbbox():
                failures.append((ms, diff.getbbox(), diff.getextrema()))
    browser.close()
assert not failures, failures
