"""Probe generic tabindex focus and original daisyUI collapse content visibility."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent
out = root.parents[1] / "target/css-collapse"
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/collapse.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "3cdca4c463e745c4cfc545f7d952b5715068e2da1180e4111bd0ea0b4a3323ea"
(out / "collapse.css").write_bytes(sheet)
markup = """<div class="comparison-root">
<div tabindex="0" class="collapse">
  <div class="collapse-title">Expand</div>
  <div class="collapse-content"><div class="marker"></div></div>
</div>
<button>After</button>
</div>"""
css = """body {margin:0} .marker {background:#be2353;width:56px;height:20px}
button {background:#168c4b;width:80px;height:32px;}"""
(out / "App.rv").write_text(f'<template width="320px" height="200px">{markup}</template><style src="collapse.css"></style><style>{css}</style>', encoding="utf8")
frames = [("initial",False), ("focus",True), ("blur",True)]
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=sys.argv[sys.argv.index("--browser")+1])
    page = browser.new_page(viewport={"width":320,"height":200})
    page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
    for name, action in frames:
        if action:
            page.keyboard.press("Tab")
            steps.append({"key":"Tab"})
        assert page.evaluate("document.activeElement.localName") == {
            "initial": "body", "focus": "div", "blur": "button"
        }[name]
        page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
        steps.extend([{"advanceMs":1000}, {"screenshot":str(out / (name+".png"))}])
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
def read_frame(mode, name):
    im = Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
    assert im.size == (320, 200)
    return im


def verify(mode):
    images = []
    for name, _ in frames:
        image = read_frame(mode, name)
        count = sum(n for n, rgb in image.getcolors(64000) if rgb == (190, 35, 83))
        print(mode, name, count, flush=True)
        assert count == (56 * 20 if name == "focus" else 0)
        images.append(image)
    return images


chrome = verify("chrome")
errors = []
hosts = NativeHosts()
native = []
for mode in ("required","off"):
    for name, _ in frames:
        (out / (name+".png")).unlink(missing_ok=True)
    run = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
    if run.returncode:
        errors.append((mode, (run.stdout + run.stderr)[:500]))
        continue
    for name, _ in frames:
        (out / (mode+"-"+name+".png")).write_bytes((out / (name+".png")).read_bytes())
    native.append(verify(mode))
assert (out / "collapse.css").read_bytes() == sheet
if errors:
    raise RuntimeError(errors)
for (name, _), reference, shared, compiled in zip(frames, chrome, *native, strict=True):
    assert ImageChops.difference(shared, compiled).getbbox() is None
    diff = ImageChops.difference(reference, shared)
    print(name, "whole-frame RGB difference bounds", diff.getbbox())
    if "--strict" in sys.argv:
        assert diff.getbbox() is None
