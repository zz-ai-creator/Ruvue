"""Check flattened flex geometry, source selectors, inheritance and visibility."""
import argparse
import sys
import json
import subprocess
from pathlib import Path
from native_hosts import NativeHosts
from browser_case import chrome, page_for


def prepare(browser, out, options):
    html = """<div class="row"><button>First</button><div class="group">
<section><button>Middle</button></section><button>Next</button>
</div><button>Last</button></div><button>Toggle</button>"""
    css = """
body{margin:0}
.row{display:flex;gap:8px;width:320px;height:50px}
button{box-sizing:border-box;width:50px;height:40px}
.group,section{display:contents;width:300px;padding:20px;background:red}
.group{--child-width:70px}
.group > section > button{width:var(--child-width)}
section + button{width:60px}
.row > button:nth-child(3){width:80px}
"""
    if ("--grid" in options):
        css = css.replace("display:flex", "display:grid;grid-template-columns:90px 90px 90px;grid-auto-rows:40px").replace("height:50px","height:90px")
        css = css.replace(".group,section{display:contents;width:300px;padding:20px;background:red}",
                          "@supports (display:contents){.group,section{display:contents;width:300px;padding:20px;background:red}}")
    native = html.replace('class="group"', 'class="group" v-show="shown"').replace(
        '<button>Toggle', '<button @click="toggle()">Toggle')
    source = """<script lang="rust">struct State {shown:bool} fn init()->State {State{shown:true}} impl State {fn toggle(&mut self){self.shown=!self.shown;}}</script>""" + f'<template><window width="320px" height="180px">{native}</window></template><style>{css}</style>'
    (out / "App.rv").write_text(source, encoding="utf8")
    steps = []
    with page_for(browser, 320, 180) as page:
        page.set_content(f"<!doctype html><style>{css}</style>{html}")
        for cycle, visible in enumerate([True,False,True]):
            if steps:
                steps.append({"click":"Toggle"})
                page.get_by_text("Toggle").click()
                page.locator(".group").evaluate("(el,v)=>el.style.display=v?'':'none'", visible)
            for label in ["First","Middle","Next","Last"]:
                box = page.get_by_text(label, exact=True).bounding_box()
                if not visible and label in ("Middle","Next"):
                    assert box is None
                    steps.append({"assertHidden":label})
                else:
                    assert box and box["width"] == dict(First=50,Middle=70,Next=60,Last=80)[label], box
                    steps.append({"assertBounds":dict(box,label=label,tolerance=0)})
            if cycle:
                # Reverse traversal from Toggle crosses the flattened group only
                # when it is visible, including after a hide/show cycle.
                for expected in ("Last", "Next" if visible else "First"):
                    page.keyboard.press("Shift+Tab")
                    assert page.evaluate("document.activeElement.textContent") == expected
                    steps.extend([{"key":"Shift+Tab"}, {"assertFocused":expected}])
    return steps


def check_diagnostics(cli, out):
    source = (out / "App.rv").read_text(encoding="utf8")
    bad = out / "Dynamic.rv"
    bad.write_text(source.replace("</style>", "@media (min-width:400px){.group{display:block}}</style>"), encoding="utf8")
    result = subprocess.run([cli, "check", bad], capture_output=True)
    assert result.returncode and b"Changing display:contents" in result.stderr + result.stdout, result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--grid", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-contents"
    if args.grid:
        out = out.with_name(out.name + "-grid")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps),encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required","off"):
        result = hosts.run(args.cli.resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1500])
        print(mode, "contents matched Chrome")

    check_diagnostics(args.cli.resolve(), out)
