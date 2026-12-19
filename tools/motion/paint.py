"""Freeze real Chromium animations and compare their geometry and colors with Ruvis."""
from pathlib import Path
import io
import json
import os
import subprocess
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

os.chdir(Path(__file__).resolve().parents[2])
out = Path("target/motion-paint").resolve()
out.mkdir(exist_ok=True, parents=True)
example = Path("examples/motion")
entry = example / "Tracks.rv"
style = (example / "tracks.css").read_text() + entry.read_text().split('@import "./tracks.css";')[1].split("</style>")[0]
html = """<style>body{margin:0}</style><style>""" + style + """</style>
<main class="stage"><div class="box paint"></div><div class="box travel"></div>
<div class="box layout"></div><div class="box layers"></div>
<svg width="64" height="24"><path class="morph" fill="currentColor"></path></svg>
<div class="box gradient"></div><div class="caption">Sample</div></main>"""
times = [0, 100, 250, 500, 600, 750, 1000, 1250]
report = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    for theme in ("light", "dark"):
        steps = []
        last = 0
        for ms in times:
            if ms:
                steps.append({"advanceMs": ms-last})
            steps.append({"screenshot": str(out / f"{theme}-{ms}.png")})
            last = ms
        steps.extend([{"click": "Pause"}, {"screenshot": str(out / f"{theme}-pause.png")},
                      {"advanceMs": 400}, {"screenshot": str(out / f"{theme}-held.png")}])
        scenario = out / f"{theme}.json"
        scenario.write_text(json.dumps(steps))
        run = subprocess.run([sys.argv[1], "test", entry, "--theme", theme, "--scenario", scenario, "--json"], capture_output=True)
        (out / f"{theme}-host.json").write_bytes(run.stdout)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr).decode(errors="replace")[:1000])
        page = browser.new_page(viewport={"width": 320, "height": 320}, color_scheme=theme)
        # Freeze the document timeline before constructing the page. Otherwise
        # compositor animations may run for a frame before pause() takes effect.
        session = page.context.new_cdp_session(page)
        session.send("Animation.enable")
        session.send("Animation.setPlaybackRate", {"playbackRate": 0})
        page.set_content(html)
        for ms in times:
            page.evaluate("""async t => {
                const animations = document.getAnimations()
                for (const a of animations) a.pause()
                await Promise.all(animations.map(a => a.ready))
                for (const a of animations) a.currentTime = t
                if (animations.some(a => a.playState !== "paused" || a.currentTime !== t))
                    throw Error("Animation clock did not freeze")
            }""", ms)
            frames = [page.screenshot() for _ in range(5)]
            assert len(set(frames)) == 1
            (out / f"{theme}-{ms}-chrome.png").write_bytes(frames[0])
            actual = Image.open(out / f"{theme}-{ms}.png").convert("RGB")
            ref = Image.open(io.BytesIO(frames[0])).convert("RGB")
            # Compare fully covered glyph ink independently of the font rasterizer.
            caption = (16, 232, 100, 246)
            ink = [min(im.crop(caption).get_flattened_data()) for im in (actual, ref)]
            assert ink[0] == ink[1] and ink[0][1:] == (0, 0), (theme, ms, ink)
            differences = {}
            for name, y in zip(("paint","travel","layout","layers","morph","gradient"), (16,52,88,124,160,196)):
                box = (0,y-4,240,y+28)
                diff = ImageChops.difference(actual.crop(box),ref.crop(box))
                differences[name] = [sum(p != (0,0,0) for p in diff.get_flattened_data()),max(v for _,v in diff.getextrema())]
            report.append({"theme":theme,"ms":ms,"diff":differences})
        page.close()
    browser.close()
(out / "report.json").write_text(json.dumps(report, indent=2))
for r in report[:len(times)]:
    print(r["ms"], r["diff"])
if any(count for r in report for count, peak in r["diff"].values()):
    raise SystemExit("Strict crop differences remain")
