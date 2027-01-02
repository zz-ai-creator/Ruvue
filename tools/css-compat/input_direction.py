"""Check direction-sensitive spacing for direct daisyUI inputs."""
from pathlib import Path
import hashlib
import json
import sys

from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent


def prepare(browser, out, options):
    sheet = (root / "node_modules/daisyui/components/input.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == "135bdfc5dff80630f2f97776171d18170159115d96423aafe5ab3ed741494e44"
    (out / "input.css").write_bytes(sheet)
    markup = """<div class="comparison-root">
<input type="email" dir="rtl" class="input" aria-label="Email" v-model="state.email"/>
<input type="text" dir="rtl" class="input" aria-label="Text" v-model="state.text"/>
</div>"""
    css = """:root {--color-base-100:#be2353;--color-base-content:black;--depth:1;--border:1px;--radius-field:4px;}
body {margin:0;}
.comparison-root {display:flex;flex-direction:column;gap:16px;align-items:flex-start;}
input {box-sizing:border-box;margin-inline-start:24px;}
"""
    (out / "App.rv").write_text(f'<template width="400px" height="180px">{markup}</template><script lang="rust">#[derive(Default)] struct State {{email:String,text:String}}</script><style src="input.css"></style><style>{css}</style>', encoding="utf8")
    with page_for(browser, 400, 180) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        print(page.locator("input").evaluate_all("els=>els.map(e=>[getComputedStyle(e).direction,e.getBoundingClientRect().x,e.getBoundingClientRect().width])"))
        page.screenshot(path=out / "chrome.png", animations="disabled")
    steps = [{"advanceMs": 1000}, {"screenshot": str(out / "native.png")}]

    def verify(tag):
        image = Image.open(out / "native.png").convert("RGB")
        image.save(out / (tag + ".png"))
        chrome = reference_rgb(out / "chrome.png")
        if tag == "off":
            assert ImageChops.difference(Image.open(out / "required.png").convert("RGB"), image).getbbox() is None
        assert (out / "input.css").read_bytes() == sheet
        for mode, image in zip(("chrome", tag), [chrome, image],strict=True):
            for y in [20,76]:
                xs=[x for x in range(400) if image.getpixel((x,y))==(190,35,83)]
                print(mode,y,(min(xs),max(xs)) if xs else None)

                assert xs == list(range(25,343) if y==20 else range(1,319)), (mode,y)
        diff = ImageChops.difference(chrome,image)
        print("RGB", diff.getbbox(), sum(diff.getpixel((x,y)) != (0,0,0) for y in range(diff.height) for x in range(diff.width)))
        if "--strict" in options:
            assert diff.getbbox() is None

    return steps, verify


if __name__ == "__main__":
    out = root.parents[1] / "target/css-input-direction"
    out.mkdir(parents=True, exist_ok=True)
    with chrome(sys.argv[sys.argv.index("--browser")+1]) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        run = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:1800])
        verify(mode)
