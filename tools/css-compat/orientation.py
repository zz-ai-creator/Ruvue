"""Check portrait, square and landscape viewport selection on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts, rust_fixture
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path, required=True)
parser.add_argument("--logical",action="store_true")
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / ("target/css-media-logic" if args.logical else "target/css-orientation")
out.mkdir(exist_ok=True, parents=True)
css = """
body {margin:0;background:white}
.panel {width:160px;height:96px;background:black}
.child {height:40px;width:20px;background:blue}
@media (orientation: portrait) {
  .panel {background:#9030c0}
  @media (orientation: landscape) {.panel {background:red}}
}
@media (orientation: landscape) {.panel {background:#208040}}
@media (240px < width <= 320px) and (orientation: landscape) {
  .child {width:120px}
}
@media (orientation: portrait) and (width = 240px) {.child {width:64px}}
@media (prefers-reduced-motion: reduce) {.child {height:24px}}
"""
if args.logical:
    css = """
body {margin:0;background:white}
.panel {width:160px;height:96px;background:black}
.child {height:40px;width:20px;background:blue}
@media not screen and (240px <= width <= 320px) and (orientation:landscape) {
  .panel {background:#9030c0}
}
@media ((width = 240px) or (height > 300px)) and (not (aspect-ratio:1/1)) {
  .child {width:96px}
}
@media not ((width <= 240px) or (width > 320px)) {
  .child {height:60px}
}
@media screen and ((width > 320px) or (height = 320px)) {
  .child {background:#208040}
}
@media not print and (width = 1px) {
  .panel {width:152px}
}
@media not all { .panel {height:12px} }
"""
markup = '<div class="panel"><div class="child"></div></div>'
hosts = NativeHosts()
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("<!doctype html><style>" + css + "</style>" + markup)
    for w,h in [(240,320),(240,240),(320,240),(321,240)]:
        page.set_viewport_size(dict(width=w, height=h))
        assert page.evaluate("matchMedia('(orientation:landscape)').matches") == (w > h)
        page.screenshot(path=out / f"chrome-{w}-{h}.png")
        expected = Image.open(out / f"chrome-{w}-{h}.png").convert("RGB")
        source = (f'<template><window width="{w}px" height="{h}px">{markup}</window></template>'
                  '<script lang="rust">type State=bool;</script><style>' + css + '</style>')
        for mode in ("required","off"):
            fixture = rust_fixture(out, mode, f"{w}x{h}")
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
    browser.close()
