"""Compare disclosure layout and source-tree selectors across three engines."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path, required=True)
parser.add_argument("--owner-state", action="store_true")
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / "target/css-details-content"
if args.owner_state:
    out = out.with_name(out.name + "-owner")
out.mkdir(exist_ok=True, parents=True)
markup = """<details><summary>Toggle</summary><button>One</button><button>Two</button></details>"""
css = """
body {margin:0}
details {display:block;width:240px}
summary {height:32px}
details::details-content {display:flex;flex-direction:column;padding:10px;gap:8px;padding-left:20px}
button {box-sizing:border-box;height:32px;width:90px}
details[open] > button:nth-child(2) {width:100px}
summary + button {height:40px}
details > button:last-child {width:120px}
"""
if not args.owner_state:
    css = css.replace("details::details-content", "details[open]::details-content")
    css = css.replace("details[open] > button", "details > button")
source = f'<template><window width="320px" height="240px">{markup}</window></template><style>{css}</style>'
(out / "App.rv").write_text(source, encoding="utf8")
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width":320, "height":240})
    page.set_content(f"<!doctype html><style>{css}</style>{markup}")
    for state in (False, True, False, True):
        if steps:
            page.get_by_text("Toggle").click()
            steps.append({"click":"Toggle"})
        for name, expected in [("One", (20,42,100,40)), ("Two", (20,90,120,32))]:
            rect = page.get_by_text(name, exact=True).bounding_box()
            if state:
                assert rect and tuple(rect[k] for k in ("x","y","width","height")) == expected, rect
                steps.append({"assertBounds":dict(rect, label=name, tolerance=0)})
            else:
                assert not page.get_by_text(name, exact=True).is_visible(), rect
                steps.append({"assertHidden":name})
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required","off"):
    result = hosts.run(args.cli.resolve(), out, mode)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[:2000])
    print(mode, "disclosure content bounds matched Chrome")
