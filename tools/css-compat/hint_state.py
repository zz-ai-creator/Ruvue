"""Compare legacy control states with the standard Chrome owner selector."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", required=True)
parser.add_argument("--script", action="store_true")
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / ("target/css-hint-state" + ("-script" if args.script else ""))
out.mkdir(parents=True, exist_ok=True)
script = ('<script setup lang="ts">const field=ref("")</script>' if args.script
          else '<script lang="rust">type State=String;</script>')
markup = '<input class="field" aria-label="Field" placeholder="Hint"/>'
native = markup.replace("<input ", '<input v-model="' + ("field" if args.script else "state") + '" ')
css = """
body {margin:0}
.field {appearance:none;box-sizing:border-box;width:130px;height:44px;color:blue}
.field:-moz-placeholder {width:210px}
.field:-ms-input-placeholder {color:red}
.field::placeholder {color:green;opacity:1}
.field:not(:-ms-input-placeholder) {height:52px}
"""
(out/"App.rv").write_text('<template><window width="320px" height="160px">' + native +
                           '</window></template>' + script + '<style src="state.css"></style>',encoding="utf8")
(out/"state.css").write_text(css,encoding="utf8")
standard = css.replace(":-moz-placeholder",":placeholder-shown").replace(":-ms-input-placeholder",":placeholder-shown")
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width":320,"height":160})
    page.set_content("<!doctype html><style>"+standard+"</style>"+markup)
    for action in [None,"Tab","x","Backspace","Space","Backspace"]:
        if action:
            page.keyboard.press(action)
            steps.append({"type":"x"} if action=="x" else {"key":action})
        field = page.get_by_label("Field")
        empty = not field.input_value()
        width,height = (210,44) if empty else (130,52)
        box = field.bounding_box()
        assert (box["width"],box["height"]) == (width,height)
        colors = field.evaluate("e=>[getComputedStyle(e).color,getComputedStyle(e,'::placeholder').color]")
        assert colors == ["rgb(255, 0, 0)" if empty else "rgb(0, 0, 255)", "rgb(0, 128, 0)"]
        steps.extend([{"assertBounds":{"label":"Field","width":width,"height":height,"tolerance":0}},
                      {"assertStyle":{"label":"Field","color":"#ff0000" if empty else "#0000ff","placeholderColor":"#008000"}}])
    browser.close()
(out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
hosts = NativeHosts()
for mode in ("required","off"):
    result = hosts.run(args.cli.resolve(),out,mode)
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1800])
    print(mode,"six owner states and independent hint ink passed")
