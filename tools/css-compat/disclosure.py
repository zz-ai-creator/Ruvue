"""Verify native disclosure activation, expansion, selectors and focus order."""
from pathlib import Path
import json
import argparse
import subprocess
from browser_case import chrome, page_for

from native_hosts import NativeHosts

source = """<template><window width="400px" height="300px">
<details><summary>More</summary><button hidden>Secret</button><button>Inside</button></details>
<details open><summary>Other</summary><button>Second</button></details>
<button>After</button>
</window></template>
<script lang="rust">type State = ();</script>
<style>
details {display:flex;flex-direction:column;align-items:flex-start}
summary {box-sizing:border-box;width:120px;height:32px}
details[open] > summary {width:160px}
details:open > summary {height:40px}
</style>"""



def state(label, content, opened):
    return [
        {"assertHidden": "Secret"},
        {"assertSemantics": {"label": label, "role": "Button", "expanded": opened}},
        {"assertBounds": {"label": label, "width": 160 if opened else 120,
                          "height": 40 if opened else 32, "tolerance": 0}},
        {"assertVisible" if opened else "assertHidden": content},
    ]


steps = [
    *state("More", "Inside", False), *state("Other", "Second", True),
    {"key": "Tab"}, {"assertFocused": "More"}, {"key": "Enter"},
    *state("More", "Inside", True), {"key": "Tab"}, {"assertFocused": "Inside"},
    {"click": "More"}, *state("More", "Inside", False),
    {"assertFocused": "More"}, {"key": "Tab"}, {"assertFocused": "Other"},
    {"key": "Space"}, *state("Other", "Second", False), {"key": "Tab"},
    {"assertFocused": "After"}, {"click": "More"}, *state("More", "Inside", True),
]
def check_browser(browser):
    with page_for(browser, 400, 300) as page:
        html = source.split("<window", 1)[1].split(">", 1)[1].split("</window>")[0]
        page.set_content("<!doctype html><style>" + source.split("<style>")[1] + html)
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "key":
                page.keyboard.press(value)
            elif action == "click":
                page.get_by_text(value, exact=True).click()
            elif action == "assertSemantics":
                item = page.get_by_text(value["label"], exact=True)
                assert item.evaluate("el => el.parentElement.open") == value["expanded"], step
            elif action == "assertBounds":
                box = page.get_by_text(value["label"], exact=True).bounding_box()
                assert box and all(box[k] == value[k] for k in ("width", "height")), (step, box)
            elif action == "assertFocused":
                assert page.evaluate("document.activeElement.textContent.trim()") == value, step
            elif action in ("assertVisible", "assertHidden"):
                assert page.get_by_text(value, exact=True).is_visible() == (action == "assertVisible"), step
            else:
                raise AssertionError(step)


def check_diagnostics(cli, out):
    for invalid, diagnostic in (("<details><summary>A</summary><summary>B</summary></details>", "single summary"),
                                ("<summary>Alone</summary>", "inside details"),
                                ("<details><button>Body</button></details>", "leading summary"),
                                ('<details name="g"><summary>Title</summary></details>', "Grouped details")):
        bad = out / "Bad.rv"
        bad.write_text("<template><window>" + invalid + "</window></template>"
                       '<script lang="rust">#[derive(Default)] struct State {}</script>', encoding="utf8")
        result = subprocess.run([cli, "check", bad], capture_output=True)
        assert result.returncode and diagnostic.encode() in result.stderr + result.stdout, result

# Changing author visibility while collapsed must not expose either child.
dynamic = """<script lang="rust">struct State {shown:bool} fn init()->State {State{shown:false}} impl State {fn change(&mut self){self.shown=!self.shown;}}</script>
<template><window width="400px" height="300px">
<details><summary>Toggle</summary>
<button v-show="shown">Positive</button>
<button :hidden="shown">Negative</button>
</details><button @click="change()">Change</button>
</window></template>"""
def fixtures():
    yield "rust", source, steps
    yield "scriptless", source.replace("type State = ();", "type State = i32;"), steps
    actions = []
    for action, positive, negative in [
        (None, False, False), ("Change", False, False), ("Toggle", True, False),
        ("Change", False, True), ("Toggle", False, False), ("Toggle", False, True),
    ]:
        if action:
            actions.append({"click": action})
        for label, visible in [("Positive", positive), ("Negative", negative)]:
            actions.append({"assertVisible" if visible else "assertHidden": label})
    yield "dynamic", dynamic, actions


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-disclosure"
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        check_browser(browser)
    check_diagnostics(args.cli.resolve(), out)
    for name, content, actions in fixtures():
        (out / "App.rv").write_text(content, encoding="utf8")
        (out / "steps.json").write_text(json.dumps(actions), encoding="utf8")
        hosts = NativeHosts()
        for mode in ("required", "off"):
            hosts.run(args.cli.resolve(), out, mode).check_returncode()
