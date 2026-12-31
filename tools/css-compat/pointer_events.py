"""Check CSS hit testing against Chrome with a pointer-events=1 renderer."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = """<div class="stage"><button>Below</button><div class="layer"><button>Above</button><button class="child">Child</button></div><input type="checkbox" aria-label="Enable"/></div>"""
    css = """
body {margin:0}
.stage {position:relative;width:240px;height:180px}
button,.layer,input {position:absolute;left:0;top:0;width:100px;height:50px;margin:0}
.layer {pointer-events:none;width:220px}
.child {left:110px;pointer-events:auto}
input {top:80px;width:24px;height:24px}
.stage:has(input:checked) .layer {pointer-events:auto}
"""
    script = """<script lang="rust">
#[derive(Default)]
struct State { enabled:bool }
</script>"""
    if ("--script" in options):
        script = '<script lang="rust">struct State {enabled:bool} fn init()->State {State{enabled:false}} impl State {}</script>'
    native = markup.replace("<input ", '<input v-model="enabled" ')
    if ("--visibility" in options):
        # The hidden ancestor keeps its layout; an explicitly visible child
        # participates in both pointer hit testing and keyboard navigation.
        css = css.replace("pointer-events:none", "visibility:hidden").replace("pointer-events:auto", "visibility:visible")
    style = "<style>" + css + "</style>"
    if ("--invalid-variable" in options):
        # The earlier auto must not survive a defined, empty substitution. The
        # winning value inherits the layer's dynamic pointer-events instead.
        css += """
.layer > button:first-child { --empty: ; pointer-events:auto; pointer-events:var(--empty,auto) }
"""
        (out/"interaction.css").write_text(css, encoding="utf8")
        style = '<style src="interaction.css"></style>'
    (out/"App.rv").write_text('<template><window width="320px" height="240px">' + native +
                              '</window></template>' + script + style,encoding="utf8")
    steps = []
    with page_for(browser, 320, 240) as page:
        page.set_content("<!doctype html><style>"+css+"</style>"+markup)
        for point, expected in [([30,25],"Below"), (None,"Child" if ("--visibility" in options) else "Above"), ([150,25],"Child"),
                                ([12,92],None), ([30,25],"Above"), ([12,92],None), ([30,25],"Below")]:
            if point:
                page.mouse.click(*point)
                steps.extend([{"pointerDown":point},{"pointerUp":point}])
            else:
                page.keyboard.press("Tab")
                steps.append({"key":"Tab"})
            if expected:
                assert page.evaluate("document.activeElement.textContent") == expected
                steps.append({"assertFocused":expected})
    return steps


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--script", action="store_true")
    parser.add_argument("--invalid-variable", action="store_true")
    parser.add_argument("--visibility", action="store_true")
    args = parser.parse_args()
    if args.visibility and args.invalid_variable:
        parser.error("--invalid-variable tests pointer-events")
    folder = "css-pointer-events" + ("-script" if args.script else "")
    if args.visibility:
        folder += "-visibility"
    if args.invalid_variable:
        folder += "-invalid-variable"
    out = Path(__file__).resolve().parents[2] / "target" / folder
    out.mkdir(parents=True, exist_ok=True)
    with chrome(args.browser) as browser:
        steps = prepare(browser, out, sys.argv[1:])
    (out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required","off"):
        result = hosts.run(args.cli.resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:2000])
