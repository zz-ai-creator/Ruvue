"""Check overlay scrollbar suppression, input and restoration separately."""
import argparse
import sys
import json
from pathlib import Path
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from native_hosts import NativeHosts


def prepare(browser, out, options):
    markup = """<div class="stage"><div class="pane"><div class="top"></div><div class="bottom"></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
    css = """
body {margin:0}
.stage,.pane {display:flex;flex-direction:column;align-items:flex-start}
.stage {gap:12px}
.pane {width:120px;height:80px;overflow:auto;overscroll-behavior:contain}
.top,.bottom {width:100%;height:80px;flex-shrink:0}
.top {background:#ef3020}
.bottom {background:#186bcc}
.stage:has(:checked) .pane::-webkit-scrollbar {display:none}
"""
    script = ('<script lang="rust">struct State {toggle:bool} fn init()->State {State{toggle:false}} impl State {}</script>' if ("--script" in options)
              else '<script lang="rust">type State=bool;</script>')
    native = markup.replace('<input ', '<input v-model="' + ("toggle" if ("--script" in options) else "state") + '" ').replace('<div class="pane"', '<div scrollbars="auto" class="pane"')
    (out/"App.rv").write_text('<template><window width="320px" height="160px">' + native + '</window></template>' + script + '<style>' + css + '</style>', encoding="utf8")
    steps = []
    with page_for(browser, 320, 160) as page:
        page.set_content("<!doctype html><style>"+css+"</style>"+markup)
        for i, action in enumerate([None, "Toggle", 1000, "Toggle", -1000]):
            if action == "Toggle":
                page.get_by_label(action).click()
                steps.append({"click":action})
            elif action:
                page.locator(".pane").evaluate("(e,y)=>e.scrollTop=y",action)
                steps.append({"wheel":{"at":[30,30],"deltaY":action}})
            page.screenshot(path=out/f"chrome-{i}.png")
            steps.append({"screenshot":str(out/f"step-{i}.png")})

    def verify(mode):
        for i in range(5):
            def region(name):
                return Image.open(out/f"{name}-{i}.png").convert("RGB").crop((0,0,120,80))
            actual = region("step")
            actual.save(out/f"{mode}-{i}.png")
            if mode == "off":
                assert ImageChops.difference(actual,region("required")).getbbox() is None
            expected = region("chrome")
            delta = ImageChops.difference(actual,expected).getbbox()
            print(mode,i,delta)
            if i in (1,2):
                assert delta is None
            else:
                # Native overlay bars and desktop Chrome use different default skins.
                assert delta and delta[0] >= 110
            assert actual.getpixel((30,30)) == ((24,107,204) if i in (2,3) else (239,48,32))

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--script", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-scrollbar" + ("-script" if args.script else ""))
    out.mkdir(parents=True, exist_ok=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out/"steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for i in range(5):
            (out/f"step-{i}.png").unlink(missing_ok=True)
        result = hosts.run(args.cli.resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1600])
        verify(mode)
