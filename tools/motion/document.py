"""Check viewport paint ownership and independently animated document boxes."""
from pathlib import Path
import json
import os
import subprocess
import sys

from PIL import Image
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[2]
out = root / "target/motion-document"
out.mkdir(exist_ok=True, parents=True)
cli = Path(sys.argv[1]).resolve()
css = """
body { margin:10px; width:60px; height:40px; background-color:#ff0000;
       animation: tint 1s linear both; }
@keyframes tint { from { background-color:#ff0000; } to { background-color:#0000ff; } }
@media (prefers-reduced-motion: reduce) {
  html { background-color:#008000; }
  body { animation:none; }
}
"""
(out / "library.css").write_text(css)
(out / "App.rv").write_text("""<script lang="rust">
type State = ();
</script>
<template><window width="160px" height="100px"><div/></window></template>
<style src="./library.css"></style>""")
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    for mode in ("no-preference", "reduce"):
        page = browser.new_page(viewport={"width": 160, "height": 100}, reduced_motion=mode)
        page.set_content("<style>" + css + "</style><div></div>")
        steps = []
        for ms in (0, 500, 1000):
            if ms:
                steps.append({"advanceMs": 500})
            steps.append({"screenshot": str(out / f"{mode}-{ms}.png")})
            page.evaluate("""async t => {
                const animations = document.getAnimations()
                animations.forEach(a => a.pause())
                await Promise.all(animations.map(a => a.ready))
                animations.forEach(a => a.currentTime = t)
            }""", ms)
            frames = [page.screenshot() for _ in range(5)]
            assert len(set(frames)) == 1
            (out / f"chrome-{mode}-{ms}.png").write_bytes(frames[0])
        other = "reduce" if mode == "no-preference" else "no-preference"
        for label, preference in [("switch", other), ("restore", mode)]:
            page.emulate_media(reduced_motion=preference)
            page.evaluate("""async () => {
                const players = document.getAnimations()
                players.forEach(a => a.pause())
                await Promise.all(players.map(a => a.ready))
                players.forEach(a => a.currentTime = 0)
            }""")
            frames = [page.screenshot() for _ in range(5)]
            assert len(set(frames)) == 1
            (out / f"chrome-{mode}-{label}.png").write_bytes(frames[0])
            steps += [{"setMotion": preference}, {"screenshot": str(out / f"{mode}-{label}.png")}]
        page.close()
        (out / "steps.json").write_text(json.dumps(steps))
        (out / "Static.rv").write_text((out / "App.rv").read_text().split("</script>", 1)[1])
        executables = set()
        for host, entry in [("required", "App.rv"), ("off", "Static.rv")]:
            run = subprocess.run([cli, "test", entry, "--motion", mode, "--scenario", "steps.json", "--json"],
                                 cwd=out, capture_output=True, env=dict(os.environ, RUVUE_DEV_HOST=host))
            (out / f"{host}-{mode}.json").write_bytes(run.stdout)
            if run.returncode:
                raise RuntimeError((run.stdout + run.stderr)[:1200])
            report = json.loads(run.stdout)
            assert report["requiresVm"] is False
            executables.add(report["executable"])
            for ms in (0, 500, 1000, "switch", "restore"):
                actual = Image.open(out / f"{mode}-{ms}.png").convert("RGB")
                expected = Image.open(out / f"chrome-{mode}-{ms}.png").convert("RGB")
                assert actual.size == expected.size and actual.tobytes() == expected.tobytes(), (host, mode, ms)
            print(host, mode, "5 full frames passed", flush=True)
        assert len(executables) == 2, executables
    browser.close()
