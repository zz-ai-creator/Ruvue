"""Check portrait, square and landscape viewport selection on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts, rust_fixture
from PIL import Image, ImageChops
from browser_case import chrome, page_for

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
logical_css = """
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

SIZES = [(240,320), (240,240), (320,240), (321,240)]


def fixtures(browser, folder, logical):
    style = logical_css if logical else css
    with page_for(browser, *SIZES[0]) as page:
        page.set_content("<!doctype html><style>" + style + "</style>" + markup)
        for w, h in SIZES:
            page.set_viewport_size(dict(width=w, height=h))
            assert page.evaluate("matchMedia('(orientation:landscape)').matches") == (w > h)
            slot = f"{w}x{h}"
            reference = folder / f"chrome-{w}-{h}.png"
            page.screenshot(path=reference)
            source = (f'<template><window width="{w}px" height="{h}px">{markup}</window></template>'
                      '<script lang="rust">type State=bool;</script><style>' + style + '</style>')
            yield slot, source, reference


def compare(path, reference):
    actual = Image.open(path).convert("RGB")
    expected = Image.open(reference).convert("RGB")
    assert actual.size == expected.size
    delta = ImageChops.difference(actual,expected).getbbox()
    assert delta is None, (path, delta)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--logical", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-media-logic" if args.logical else "target/css-orientation")
    out.mkdir(exist_ok=True, parents=True)
    hosts = NativeHosts()
    with chrome(args.browser) as browser:
        for key, source, reference in fixtures(browser, out, args.logical):
            for mode in ("required","off"):
                fixture = rust_fixture(out, mode, key)
                (fixture / "App.rv").write_text(source, encoding="utf8")
                path = out / reference.name.replace("chrome", mode)
                path.unlink(missing_ok=True)
                (fixture / "steps.json").write_text(json.dumps([{"screenshot":str(path)}]), encoding="utf8")
                result = hosts.run(args.cli.resolve(), fixture, mode)
                if result.returncode:
                    raise RuntimeError((result.stdout+result.stderr)[:1600])
                compare(path, reference)
