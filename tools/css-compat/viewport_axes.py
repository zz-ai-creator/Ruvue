"""Check height, aspect-ratio and intersecting viewport boundaries on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts, rust_fixture
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path, required=True)
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / "target/css-viewport-axes"
out.mkdir(exist_ok=True, parents=True)
css = """
body {margin:0;background:white}
.panel {width:160px;height:96px;background:black}
.child {height:40px;width:20px;background:blue}
@media (min-height: 15em) {.panel {background:#208040}}
@media (height > 240px) {.panel {background:#9030c0}}
@media (240px <= height < 241px) and (orientation:landscape) {
  .child {height:32px}
}
@media (aspect-ratio >= 4/3) {.child {width:80px}}
@media (min-aspect-ratio: 4/3) and (max-aspect-ratio: 4/3) {
  @media (width = 320px) {.child {width:120px}}
}
@media (4/3 < aspect-ratio <= 2/1) {.child {width:140px}}
@media (prefers-reduced-motion: reduce) {.child {height:24px}}
"""
markup = '<div class="panel"><div class="child"></div></div>'
hosts = NativeHosts()
initial_fixtures = {}
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("<!doctype html><style>" + css + "</style>" + markup)
    for w,h in [(320,240),(320,239),(320,241),(240,240)]:
        page.set_viewport_size(dict(width=w, height=h))
        assert page.evaluate("matchMedia('(orientation:landscape)').matches") == (w > h)
        assert page.evaluate("matchMedia('(aspect-ratio:4/3)').matches") == (3*w == 4*h)
        page.screenshot(path=out / f"chrome-{w}-{h}.png")
        expected = Image.open(out / f"chrome-{w}-{h}.png").convert("RGB")
        source = (f'<template><window width="{w}px" height="{h}px">{markup}</window></template>'
                  '<script lang="rust">type State=bool;</script><style>' + css + '</style>')
        for mode in ("required","off"):
            fixture = rust_fixture(out, mode, f"{w}x{h}")
            initial_fixtures[mode] = fixture
            (fixture / "App.rv").write_text(source, encoding="utf8")
            path = out / f"{mode}-{w}-{h}.png"
            path.unlink(missing_ok=True)
            (fixture / "steps.json").write_text(json.dumps([{"screenshot":str(path)}]), encoding="utf8")
            result = hosts.run(args.cli.resolve(), fixture, mode)
            if result.returncode:
                raise RuntimeError((result.stdout+result.stderr)[:1600])
            actual = Image.open(path).convert("RGB")
            assert actual.size == expected.size
            delta = ImageChops.difference(actual,expected).getbbox()
            assert delta is None, (mode,w,h,delta)
            print(mode,w,h,"RGB identical")
    # Keep one mounted tree while moving through both strict edges and back.
    # A physical resize at constant logical size must not move a media boundary.
    frames=[]
    for index,(w,h,scale) in enumerate([(320,240,1),(320,239,1),(320,241,1),(240,240,1),(320,240,2),(320,240,1)]):
        ref=browser.new_page(viewport={"width":w,"height":h},device_scale_factor=scale)
        ref.set_content("<!doctype html><style>"+css+"</style>"+markup)
        ref.screenshot(path=out/f"resize-chrome-{index}.png")
        ref.close()
        frames.append(dict(width=w,height=h,scale=scale))
    browser.close()
# Start the live scenario from the final initial-mount fixture, as before.
for mode in ("required","off"):
    fixture = initial_fixtures[mode]
    steps=[]
    for i,viewport in enumerate(frames):
        path=out/f"resize-{mode}-{i}.png"
        path.unlink(missing_ok=True)
        steps.extend([{"setViewport":viewport},{"screenshot":str(path)}])
    (fixture/"steps.json").write_text(json.dumps(steps),encoding="utf8")
    result=hosts.run(args.cli.resolve(),fixture,mode)
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    for i,viewport in enumerate(frames):
        actual=Image.open(out/f"resize-{mode}-{i}.png").convert("RGB")
        expected=Image.open(out/f"resize-chrome-{i}.png").convert("RGB")
        assert actual.size==expected.size,(mode,viewport,actual.size)
        delta=ImageChops.difference(actual,expected).getbbox()
        assert delta is None,(mode,viewport,delta)
    print(mode,"six live resize frames RGB identical")

    invalid={"setViewport":{"width":0,"height":240,"scale":1}}
    (fixture/"steps.json").write_text(json.dumps([invalid]),encoding="utf8")
    rejected=hosts.run(args.cli.resolve(),fixture,mode)
    assert rejected.returncode, "A zero-sized viewport must be rejected"
    diagnostic=json.loads(rejected.stdout)["diagnostics"][0]
    assert diagnostic["action"]=="setViewport" and "Invalid viewport width" in diagnostic["message"], diagnostic
