"""Check select indicator visibility without imposing one engine's glyph on another."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from PIL import Image, ImageChops
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = """<div class="stage"><select aria-label="Mode"><option value="">First</option><option value="b">Second</option></select><input type="checkbox" aria-label="Hide"/></div>"""
    css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px}
select {box-sizing:border-box;width:160px;height:40px;background:white;border:0;outline:0;color:black}
.stage:has(input:checked) select::picker-icon {display:none!important}
select::picker-icon {display:block}
"""
    script = """<script lang="rust">
#[derive(Default)]
struct State { mode:String, hide:bool }
</script>"""
    if ("--script" in options):
        script = """<script lang="rust">struct State {mode:String,hide:bool} fn init()->State {State{mode:"".into(),hide:false}} impl State {}</script>"""
    native = markup.replace("<select ", '<select v-model="mode" ').replace("<input ", '<input v-model="hide" ')
    native_css = css.replace("::picker-icon", "::-ms-expand") if ("--ms" in options) else css
    (out/"App.rv").write_text('<template><window width="320px" height="240px">' + native +
                              '</window></template>' + script + '<style>' + native_css + '</style>',encoding="utf8")

    def check(tag):
        def glyph(index):
            return Image.open(out/f"{tag}-{index}.png").convert("RGB").crop((124,4,158,36))
        shown, hidden, restored = map(glyph,range(3))
        assert hidden.getcolors(1) == [(34*32,(255,255,255))], (tag,hidden.getcolors(4))
        assert ImageChops.difference(shown,hidden).getbbox(), tag
        assert not ImageChops.difference(shown,restored).getbbox(), tag

    steps = []
    with page_for(browser, 320, 240) as page:
        # Chrome exposes the standard pseudo-element on customizable selects.
        page.set_content("<!doctype html><style>select{appearance:base-select}"+css+"</style>"+markup)
        for i in range(3):
            if i:
                page.get_by_label("Hide").click()
                steps.append({"click":"Hide"})
            if i == 1:
                page.get_by_label("Mode").select_option("b")
                steps.extend([{"click":"Mode"}, {"assertSemantics":{"label":"Mode","role":"Select","expanded":True}},
                              {"click":"Second"}, {"assertSemantics":{"label":"Mode","role":"Select","expanded":False,"value":"Second"}}])
            page.mouse.move(300,220)
            page.screenshot(path=out/f"chrome-{i}.png")
            steps.extend([{"assertBounds":{"label":"Mode","width":160,"height":40,"tolerance":0}},
                          {"screenshot":str(out/f"step-{i}.png")}])
    check("chrome")

    def verify(mode):
        for i in range(3):
            image = Image.open(out/f"step-{i}.png").convert("RGB")
            image.save(out/f"{mode}-{i}.png")
            if mode == "off":
                other = Image.open(out/f"required-{i}.png").convert("RGB")
                assert not ImageChops.difference(image,other).getbbox()
        check(mode)
        print(mode,"indicator hidden, selectable, restored")

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--script", action="store_true")
    parser.add_argument("--ms", action="store_true")
    args = parser.parse_args()
    folder = "css-select-indicator" + ("-script" if args.script else "") + ("-ms" if args.ms else "")
    out = Path(__file__).resolve().parents[2] / "target" / folder
    out.mkdir(parents=True, exist_ok=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required","off"):
        for i in range(3):
            (out/f"step-{i}.png").unlink(missing_ok=True)
        result = hosts.run(args.cli.resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1500])
        verify(mode)
