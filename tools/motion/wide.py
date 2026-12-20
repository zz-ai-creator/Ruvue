"""Check computed animation inheritance and layer rollback on both Rust hosts."""
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image
from playwright.sync_api import sync_playwright

source = """<script lang="rust">
type State = ();
</script>
<template><window width="240px" height="150px"><div class="parent"><div class="child"/><div class="reset"/><div class="layer"/></div></window></template>
<style>
@layer base, top;
@keyframes slide { from { translate:0px; } to { translate:80px; } }
@layer base { .layer { animation:slide 2s linear both; } }
@layer top { .layer { animation:none; animation:revert-layer; } }
window { animation:inherit; background:white; }
.parent { animation:slide 1s linear both; display:flex; flex-direction:column; width:120px; height:120px; }
.child, .reset, .layer { width:20px; height:40px; background:#ff0000; }
.child { animation:inherit; animation-duration:4s; }
.reset { animation:slide 1s both; animation:unset; }
</style>
"""
cli = Path(sys.argv[1]).resolve(strict=True)
reference = {}
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 240, "height": 150})
    markup = source.split("<template>")[1].split("</template>")[0].replace("/>", "></div>")
    page.set_content("<style>body{margin:0}window{display:block}</style>" + markup
                     + "<style>" + source.split("<style>")[1])
    for name, ms in [("start", 0), ("mid", 500), ("end", 1000)]:
        count = page.evaluate("""async ms => {
            const animations = document.getAnimations();
            for (const a of animations) { a.pause(); a.currentTime = ms; }
            await Promise.all(animations.map(a => a.ready));
            return animations.length;
        }""", ms)
        assert count == 3
        frames = [page.screenshot() for _ in range(5)]
        assert len(set(frames)) == 1
        reference[name] = Image.open(io.BytesIO(frames[0])).convert("RGB")
    browser.close()

with tempfile.TemporaryDirectory(dir="target") as temp:
    root = Path(temp).resolve()
    steps = [{"screenshot": "start.png"}, {"advanceMs": 500},
             {"screenshot": "mid.png"}, {"advanceMs": 500}, {"screenshot": "end.png"}]
    (root / "steps.json").write_text(json.dumps(steps))
    hosts = set()
    for mode in ("required", "off"):
        entry = root / "App.rv"
        entry.write_text(source if mode == "required" else source.split("</script>")[1])
        result = subprocess.run([cli, "test", entry, "--scenario", "steps.json", "--json"],
                                cwd=root, capture_output=True, env=dict(os.environ, RUVUE_DEV_HOST=mode))
        assert result.returncode == 0, (result.stdout[:900], result.stderr[-600:])
        report = json.loads(result.stdout)
        assert report["ok"] and not report["requiresVm"]
        hosts.add(report["executable"])
        for name, expected in [("start",[0,0,0]), ("mid",[50,40,60]), ("end",[100,80,120])]:
            path = root / (name + ".png")
            with Image.open(path) as frame:
                rgb = frame.convert("RGB")
                edges = [next((x for x in range(rgb.width) if rgb.getpixel((x,y)) == (255,0,0)),None)
                         for y in (20,60,100)]
                print(mode,name,edges,flush=True)
                assert edges == expected
                assert rgb.size == reference[name].size
                assert rgb.tobytes() == reference[name].tobytes()
            path.unlink()
    assert len(hosts) == 2
