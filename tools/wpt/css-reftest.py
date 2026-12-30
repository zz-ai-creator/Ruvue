"""Local HTML match reftests. Kept separate from upstream WPT counts."""
from pathlib import Path
import argparse
import json
import sys

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tools/css-compat"))
from browser_case import chrome, page_for
from offline_batch import require, run

CASES = [
    ("base", 4, 3, 6, "#123456"),
    ("color", 4, 3, 6, "#a92374"),
    ("edges", 9, 7, 13, "#a92374"),
    ("reset", 0, 0, 0, "#123456"),
]
MARKUP = '<div class="box"><div class="first"></div><div class="second"></div></div>'


def check(cli, browser, out, name, pad, margin, gap, color):
    out.mkdir(parents=True, exist_ok=True)
    css = f"""
.box {{ display:flex; flex-direction:row; width:160px; height:96px;
        box-sizing:border-box; background-color:#ffffff; padding:{pad}px; gap:{gap}px }}
.first {{ width:20px; height:16px; margin-left:{margin}px; background-color:{color} }}
.second {{ width:12px; height:20px; background-color:#008040 }}
"""
    x = pad + margin
    reference = f"""<!doctype html><body style="margin:0">
<div style="position:absolute;left:{x}px;top:{pad}px;width:20px;height:16px;background:{color}"></div>
<div style="position:absolute;left:{x+20+gap}px;top:{pad}px;width:12px;height:20px;background:#008040"></div>"""
    test = f'<!doctype html><link rel="match" href="ref.html"><style>body{{margin:0}}{css}</style>{MARKUP}'
    for file, body in [("ref", reference), ("test", test)]:
        path = out / (file + ".html")
        path.write_text(body, encoding="utf8")
        with page_for(browser, 160, 96) as page:
            page.goto(path.as_uri())
            page.screenshot(path=out / (file + ".png"))
    source = out / "App.rv"
    source.write_text(f'<template><window width="160px" height="96px">{MARKUP}</window></template>'
                      f'<script setup lang="ts">const n=ref(0)</script><style>{css}</style>', encoding="utf8")
    target = out / "native.png"
    target.unlink(missing_ok=True)
    scenario = out / "steps.json"
    scenario.write_text(json.dumps([{"screenshot": str(target)}]), encoding="utf8")
    raw, _, _ = run([cli, "test", source, "--scenario", scenario, "--engine", "v8", "--json"], timeout=900)
    result = json.loads(raw)
    require(result["ok"] and not result["diagnostics"], result)
    expected = Image.open(out / "ref.png").convert("RGB")
    require(expected.size == (160, 96) and len(expected.getcolors()) == 3, name)
    for frame in ["test", "native"]:
        actual = Image.open(out / (frame + ".png")).convert("RGB")
        require(actual.size == expected.size, actual.size)
        diff = ImageChops.difference(expected, actual).getbbox()
        require(diff is None, (name, frame, diff))
    print(name, "Chrome test/reference and Ruvue RGB exact")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with chrome(args.browser) as browser:
        for case in CASES:
            check(args.cli.resolve(), browser, ROOT / "target/wpt/css" / case[0], *case)
