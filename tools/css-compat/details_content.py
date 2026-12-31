"""Compare disclosure layout and source-tree selectors across three engines."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from PIL import Image
from browser_case import chrome, page_for


def prepare(browser, out, options):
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
    if not ("--owner-state" in options):
        css = css.replace("details::details-content", "details[open]::details-content")
        css = css.replace("details[open] > button", "details > button")
    if ("--inherit" in options):
        css += """
    details {--content-width:80px;font-size:10px}
    details[open]::details-content {--content-width:120px;font-size:20px;color:rgb(10,20,30)}
    details[open] > button:nth-child(2) {font-size:inherit;width:5em;color:inherit;background:currentColor;border:0;border-radius:0}
    details > button:last-child {width:var(--content-width)}
    """
    source = f'<script lang="rust">type State=bool;</script><template><window width="320px" height="240px">{markup}</window></template><style>{css}</style>'
    (out / "App.rv").write_text(source, encoding="utf8")
    steps = []
    with page_for(browser, 320, 240) as page:
        page.set_content(f"<!doctype html><style>{css}</style>{markup}")
        for state in (False, True, False, True):
            if steps:
                page.get_by_text("Toggle").click()
                steps.append({"click":"Toggle"})
            for name, expected in [("One", (20,42,100,40)), ("Two", (20,90,120,32))]:
                rect = page.get_by_text(name, exact=True).bounding_box()
                if state:
                    assert rect and tuple(rect[k] for k in ("x","y","width","height")) == expected, rect
                    if ("--inherit" in options) and name == "One":
                        color = page.get_by_text(name, exact=True).evaluate("e => getComputedStyle(e).color")
                        assert color == "rgb(10, 20, 30)", color
                    steps.append({"assertBounds":dict(rect, label=name, tolerance=0)})
                else:
                    assert not page.get_by_text(name, exact=True).is_visible(), rect
                    steps.append({"assertHidden":name})
        if ("--inherit" in options):
            page.screenshot(path=out/"chrome.png")
            steps.append({"screenshot":str(out/"body.png")})
    return steps


def verify_inheritance(out, mode):
    observed = (out/"body.png").replace(out/f"{mode}.png")
    for path in [out/"chrome.png", observed]:
        with Image.open(path) as image:
            patch = image.convert("RGB").crop((30,52,110,72))
            assert patch.getcolors() == [(1600, (10,20,30))], (path, patch.getcolors())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--owner-state", action="store_true")
    parser.add_argument("--inherit", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-details-content"
    if args.owner_state:
        out = out.with_name(out.name + "-owner")
    if args.inherit:
        out = out.with_name(out.name + "-inherit")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required","off"):
        result = hosts.run(args.cli.resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:2000])
        if args.inherit:
            verify_inheritance(out, mode)
        print(mode, "disclosure content bounds matched Chrome")
