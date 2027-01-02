"""Exercise the original menu shadow across a pointer press and release."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from browser_case import chrome, page_for
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent


def prepare(browser, out, options):
    sheet = (root / "node_modules/daisyui/components/menu.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == "1fd72fdef8a3f7f780c5f99e4ae2fef3073a14ae5e4d85a84cdd5a48ceb91784"
    (out / "menu.css").write_bytes(sheet)
    markup = """<div class="comparison-root">
<ul class="menu"><li><button class="menu-active">Item</button></li></ul>
</div>"""
    css = """:root {--depth:1;--color-neutral:red;--color-neutral-content:white;
--size-field:0.25rem;--radius-field:0px;--color-base-content:black;}
body,ul {margin:0;}
button {width:120px;height:40px;box-sizing:border-box;}"""
    (out / "App.rv").write_text(f'<template width="320px" height="200px">{markup}</template><style src="menu.css"></style><style>{css}</style>', encoding="utf8")
    frames = [("initial","pointerMove"), ("hover","pointerMove"), ("press","pointerDown"), ("release","pointerUp")]
    steps = []
    with page_for(browser, 320, 200) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        for name, action in frames:
            point = [280,150] if name == "initial" else [40,30]
            page.mouse.move(*point)
            if action == "pointerDown":
                page.mouse.down()
            if action == "pointerUp":
                page.mouse.up()
            page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
            box = page.locator("button").bounding_box()
            assert box == {"x": 8, "y": 8, "width": 120, "height": 40}, box
            steps.extend([{action:point}, {"advanceMs":1000}, {"screenshot":str(out / (name+".png"))}])

    def verify(tag):
        for step in steps:
            if "screenshot" in step:
                path = Path(step["screenshot"])
                path.replace(out / (tag + "-" + path.name))
        assert (out / "menu.css").read_bytes() == sheet
        report = {}
        for name, _ in frames:
            chrome, shared = [
                Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
                for mode in ("chrome", tag)
            ]
            assert chrome.size == shared.size == (320, 200)
            if tag == "off":
                other = Image.open(out / ("required-" + name + ".png")).convert("RGB")
                assert ImageChops.difference(shared, other).getbbox() is None
            # The button is 40px tall below the 8px menu padding. Verify all
            # pixels below it, including shadow corners and the entire clear area.
            region = (0, 48, 320, 200)
            shadow = chrome.crop(region)
            white = Image.new("RGB", shadow.size, "white")
            visible = ImageChops.difference(shadow, white).getbbox() is not None
            assert visible == (name != "press"), name
            diff = ImageChops.difference(chrome, shared)
            report[name] = dict(changed=sum(n for n, rgb in diff.getcolors(64000) if rgb != (0, 0, 0)), bbox=diff.getbbox())
            print(name, report[name])
            assert diff.crop(region).getbbox() is None, name
        (out / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf8")
        if "--strict" in options:
            assert all(item["changed"] == 0 for item in report.values()), report

    return steps, verify


if __name__ == "__main__":
    out = root.parents[1] / "target/css-menu"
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
