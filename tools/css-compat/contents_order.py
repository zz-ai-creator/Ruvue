"""Reorder keyed children without replacing the focused button."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from browser_case import chrome, page_for


def prepare(browser, out, options):
    css = """
body{margin:0}
.row{display:flex;gap:8px;width:320px;height:60px}
.group{display:contents}
button{box-sizing:border-box;width:60px;height:40px}
.group:first-child > button{width:80px}
"""
    if ("--boxed" in options):
        css = css.replace("display:contents", "display:flex")
    script = """<script setup lang="ts">
const rows = ref([{id:"Alpha"}, {id:"Beta"}])
function reverse(){rows.value = [...rows.value].reverse()}
</script>"""
    if ("--rust" in options):
        script = """<script lang="rust">
struct Row { id: String }
struct State { rows: Vec<Row> }
fn init() -> State {
    State {rows: vec![Row{id:"Alpha".into()},Row{id:"Beta".into()}]}
}
impl State { fn reverse(&mut self) { self.rows.reverse(); } }
</script>"""
    source = script + """<template><window width="320px" height="180px">
<div class="row"><div class="group" v-for="item in rows" :key="item.id">
<button @click="reverse()">{{ item.id }}</button></div><button>End</button></div>
</window></template>""" + f"<style>{css}</style>"
    (out / "App.rv").write_text(source, encoding="utf8")
    steps = []
    with page_for(browser, 320, 180) as page:
        page.set_content(f"<!doctype html><style>{css}</style>" + """
    <div class="row"><div class="group"><button>Alpha</button></div>
    <div class="group"><button>Beta</button></div><button>End</button></div>
    <script>const row=document.querySelector('.row');
    row.querySelector('button').onclick=()=>row.insertBefore(row.children[1],row.children[0]);</script>""")
        for key, focused in [("Tab","Alpha"),("Enter","Alpha"),("Tab","End")]:
            page.keyboard.press(key)
            assert page.evaluate("document.activeElement.textContent") == focused
            steps.append({"key":key})
            for label in ("Alpha","Beta","End"):
                box = page.get_by_text(label, exact=True).bounding_box()
                steps.append({"assertBounds":dict(box,label=label,tolerance=0)})
            steps.append({"assertFocused":focused})
    return steps


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--rust", action="store_true")
    parser.add_argument("--boxed", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-order-rust" if args.rust else "target/css-order")
    if args.boxed:
        out = out.with_name(out.name+"-boxed")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required","off"):
        result = hosts.run(args.cli.resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1100])
        print(mode, "keyed order and focus matched Chrome")
