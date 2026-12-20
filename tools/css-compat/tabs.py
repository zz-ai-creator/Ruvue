"""Check original daisyUI tab panel visibility before and after a nested toggle."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent
mixed = "--mixed" in sys.argv
out = root.parents[1] / ("target/css-tabs-mixed" if mixed else "target/css-tabs")
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/tab.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "5118f9549a2ba19bd5331468de15c4fffb2c3e5727d32bd2c975c2ebdb6eba30"
(out / "tab.css").write_bytes(sheet)
caption = "Toggle" if mixed else "<span>Toggle</span>"
markup = f"""<window width="320px" height="200px">
<div class="tabs">
  <label class="tab"><input type="checkbox" aria-label="Toggle" v-model="state"/>{caption}</label>
  <div class="tab-content"><div class="marker"></div></div>
</div>
</window>"""
css = """body {margin:0} .marker {background:#be2353;width:56px;height:20px}"""
(out / "App.rv").write_text(f'<template>{markup}</template><script lang="rust">type State=bool;</script><style src="tab.css"></style><style>{css}</style>', encoding="utf8")
frames = [("initial", []), ("selected", ["Tab", "Space"]), ("reset", ["Space"])]
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=sys.argv[sys.argv.index("--browser")+1])
    page = browser.new_page(viewport={"width":320,"height":200})
    page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
    for name, action in frames:
        for key in action:
            page.keyboard.press(key)
            steps.append({"key": key})
        assert page.locator("input").is_checked() == (name == "selected")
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
        assert count == (56 * 20 if name == "selected" else 0)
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
assert (out / "tab.css").read_bytes() == sheet
if errors:
    raise RuntimeError(errors)
for (name, _), reference, shared, compiled in zip(frames, chrome, *native, strict=True):
    assert ImageChops.difference(shared, compiled).getbbox() is None
    diff = ImageChops.difference(reference, shared)
    print(name, "whole-frame RGB difference bounds", diff.getbbox())
    assert diff.getbbox() is None
