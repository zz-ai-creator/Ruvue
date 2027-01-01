"""Check original daisyUI tab panel visibility before and after a nested toggle."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from browser_case import chrome, page_for
from visual_policy import compare, regions
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent


def prepare(browser, out, options):
    mixed = "--mixed" in options
    sheet = (root / "node_modules/daisyui/components/tab.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == "5118f9549a2ba19bd5331468de15c4fffb2c3e5727d32bd2c975c2ebdb6eba30"
    (out / "tab.css").write_bytes(sheet)
    caption = "Toggle" if mixed else "<span>Toggle</span>"
    markup = f"""<div class="comparison-root">
<div class="tabs">
  <label class="tab"><input type="checkbox" aria-label="Toggle" v-model="state"/>{caption}</label>
  <div class="tab-content"><div class="marker"></div></div>
</div>
</div>"""
    css = """body {margin:0} .comparison-root {font-family:Calibri} .marker {background:#be2353;width:56px;height:20px}"""
    (out / "App.rv").write_text(f'<template width="320px" height="200px">{markup}</template><script lang="rust">type State=bool;</script><style src="tab.css"></style><style>{css}</style>', encoding="utf8")
    frames = [("initial", []), ("selected", ["Tab", "Space"]), ("reset", ["Space"])]
    steps = []
    zones = {}
    with page_for(browser, 320, 200) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        for name, action in frames:
            for key in action:
                page.keyboard.press(key)
                steps.append({"key": key})
            assert page.locator("input").is_checked() == (name == "selected")
            page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
            zones[name] = regions(page)
            steps.extend([{"advanceMs":1000}, {"screenshot":str(out / (name+".png"))}])
    def read_frame(mode, name):
        im = Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
        assert im.size == (320, 200)
        return im


    def panels(mode):
        images = []
        for name, _ in frames:
            image = read_frame(mode, name)
            count = sum(n for n, rgb in image.getcolors(64000) if rgb == (190, 35, 83))
            print(mode, name, count, flush=True)
            assert count == (56 * 20 if name == "selected" else 0)
            images.append(image)
        return images


    reference = panels("chrome")

    def verify(tag):
        for step in steps:
            if "screenshot" in step:
                path = Path(step["screenshot"])
                path.replace(out / (tag + "-" + path.name))
        assert (out / "tab.css").read_bytes() == sheet
        for (name, _), expected, actual in zip(frames, reference, panels(tag), strict=True):
            if tag == "off":
                assert ImageChops.difference(read_frame("required", name), actual).getbbox() is None
            diff = ImageChops.difference(expected, actual)
            print(name, "whole-frame RGB difference bounds", diff.getbbox())
            compare(expected, actual, zones[name])

    return steps, verify


if __name__ == "__main__":
    mixed = "--mixed" in sys.argv
    out = root.parents[1] / ("target/css-tabs-mixed" if mixed else "target/css-tabs")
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
