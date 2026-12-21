"""Check height, aspect-ratio and intersecting viewport boundaries on Chrome and both native hosts."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts, rust_fixture
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from viewport_case import live, reject_zero_width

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

SIZES = [(320,240), (320,239), (320,241), (240,240)]


def prepare(browser, out, slot):
    html = "<!doctype html><style>" + css + "</style>" + markup
    w, h = SIZES[-1] if slot == "live" else map(int, slot.split("x"))
    assert (w, h) in SIZES
    source = (f'<template><window width="{w}px" height="{h}px">{markup}</window></template>'
              '<script lang="rust">type State=bool;</script><style>' + css + '</style>')
    (out / "App.rv").write_text(source, encoding="utf8")
    if slot == "live":
        return live(browser, out, html, [(320,240,1), (320,239,1), (320,241,1),
                                         (240,240,1), (320,240,2), (320,240,1)])
    with page_for(browser, w, h) as page:
        page.set_content(html)
        assert page.evaluate("matchMedia('(orientation:landscape)').matches") == (w > h)
        assert page.evaluate("matchMedia('(aspect-ratio:4/3)').matches") == (3*w == 4*h)
        page.screenshot(path=out / "chrome-frame.png")

    def verify(mode):
        actual = Image.open(out / "frame.png").convert("RGB")
        expected = Image.open(out / "chrome-frame.png").convert("RGB")
        assert actual.size == expected.size
        assert ImageChops.difference(actual, expected).getbbox() is None, (mode, w, h)
    return [{"screenshot": str(out / "frame.png")}], verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-viewport-axes"
    out.mkdir(exist_ok=True, parents=True)
    hosts = NativeHosts()
    with chrome(args.browser) as browser:
        for slot in [f"{w}x{h}" for w, h in SIZES] + ["live"]:
            steps, verify = prepare(browser, out, slot)
            for mode in ("required", "off"):
                fixture = rust_fixture(out, mode, "240x240" if slot == "live" else slot)
                if fixture != out:
                    (fixture / "App.rv").write_bytes((out / "App.rv").read_bytes())
                for step in steps:
                    if "screenshot" in step:
                        Path(step["screenshot"]).unlink(missing_ok=True)
                (fixture / "steps.json").write_text(json.dumps(steps), encoding="utf8")
                hosts.run(args.cli.resolve(), fixture, mode).check_returncode()
                verify(mode)
                if slot == "live":
                    reject_zero_width(args.cli.resolve(), fixture, mode)
