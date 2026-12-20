"""Check dropdown visibility after pointer focus and keyboard focus."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent
out = root.parents[1] / "target/css-dropdown"
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/dropdown.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "fc4686ceb1a8da89f2b650c413a5f4bf70020c9051d4871914c82679040e8d69"
(out / "dropdown.css").write_bytes(sheet)
markup = """<window width="320px" height="200px">
<div class="dropdown dropdown-hover"><button tabindex="0">Show</button>
<div class="dropdown-content"></div></div></window>"""
css = """body {margin:0;}
.dropdown,button {width:120px;height:40px;box-sizing:border-box;}
.dropdown-content {width:100px;height:32px;top:42px;left:0;background:#be2353;}"""
(out / "App.rv").write_text(f'<template>{markup}</template><style src="dropdown.css"></style><style>{css}</style>', encoding="utf8")
frames = [("initial","pointerMove"),("hover","pointerMove"),("press","pointerDown"),
          ("release","pointerUp"),("leave","pointerMove"),("keyboard","key")]
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=sys.argv[sys.argv.index("--browser")+1])
    page = browser.new_page(viewport={"width":320,"height":200})
    page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
    for name, action in frames:
        point = [280,150] if name in ("initial","leave","keyboard") else [40,30]
        page.mouse.move(*point)
        if action == "pointerDown":
            page.mouse.down()
        if action == "pointerUp":
            page.mouse.up()
        if action == "key":
            page.keyboard.press("ArrowRight")
            point = "ArrowRight"
        page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
        box = page.locator("button").bounding_box()
        assert box == {"x": 0, "y": 0, "width": 120, "height": 40}, box
        steps.extend([{action:point}, {"advanceMs":1000}, {"screenshot":str(out / (name+".png"))}])
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required","off"):
    for name, _ in frames:
        (out / (name+".png")).unlink(missing_ok=True)
    run = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:1500])
    for name, _ in frames:
        (out / (mode+"-"+name+".png")).write_bytes((out / (name+".png")).read_bytes())
assert (out / "dropdown.css").read_bytes() == sheet
for name, _ in frames:
    chrome, shared, compiled = [
        Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
        for mode in ("chrome","required","off")
    ]
    assert ImageChops.difference(shared,compiled).getbbox() is None
    counts = [sum(n for n,color in im.getcolors(64000) if color == (190,35,83))
              for im in (chrome,shared)]
    diff = ImageChops.difference(chrome, shared)
    print(name, counts, diff.getbbox())
    expected = 0 if name in ("initial", "leave") else 3200
    assert counts == [expected, expected], (name, counts)
    assert diff.crop((0,40,320,200)).getbbox() is None, name
    if "--strict" in sys.argv:
        assert diff.getbbox() is None, name
