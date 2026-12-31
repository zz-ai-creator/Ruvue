"""Compare rounded text borders with panels and Chrome."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from visual_policy import compare, regions, reviewing


def prepare(browser, out, options):
    markup = '<div class="stage"><span class="box">Hi</span><div class="box"></div><input type="checkbox" aria-label="Ink"/></div>'
    css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:8px;padding:8px;background:white;color:#195db1}
.box {box-sizing:border-box;width:120px;height:48px;border:4px solid #195db1;
      padding:0 28px;direction:rtl;border-radius:16px 0 0 16px;
      border-start-start-radius:0;border-bottom-right-radius:16px}
.stage:has(:checked) .box {border-radius:0;border-start-start-radius:16px}
"""
    template = markup.replace('<input ', '<input v-model="state" ')
    script = 'type State=bool;'
    if ("--bound" in options):
        css += """
.stage {font-family:Calibri}
.box {border-radius:0;border-start-start-radius:0!important}
.stage:has(:checked) .box {border-start-start-radius:16px!important}
"""
        template = markup.replace('<input ', '<input v-model="state.active" ').replace(
            'class="box"', """class="box" :style="{ 'border-radius': state.radius }" """)
        markup = markup.replace('class="box"', 'class="box" style="border-radius:16px"')
        script = """struct State {active:bool,radius:f64}
impl Default for State {fn default()->Self{Self{active:false,radius:16.}}}"""
    (out / "App.rv").write_text(
        '<template><window width="200px" height="180px">' + template +
        '</window></template><script lang="rust">' + script + '</script><style>' +
        css + '</style>', encoding="utf8")
    steps = []
    frames = ["base", "changed", "reset"]
    zones = {}
    with page_for(browser, 200, 180) as page:
        page.set_content("<!doctype html><style>" + css + "</style>" + markup)
        for name in frames:
            if name == "changed":
                page.keyboard.press("Tab")
                steps.append({"key": "Tab"})
            if name != "base":
                page.keyboard.press("Space")
                steps.append({"key": "Space"})
            page.screenshot(path=out / ("chrome-" + name + ".png"))
            zones[name] = regions(page)
            steps.append({"screenshot": str(out / (name + ".png"))})

    def verify(mode):
        for name in frames:
            chrome = reference_rgb(out / ("chrome-" + name + ".png"))
            shared = Image.open(out / (name + ".png")).convert("RGB")
            shared.save(out / (mode + "-" + name + ".png"))
            if mode == "off":
                other = Image.open(out / ("required-" + name + ".png")).convert("RGB")
                assert ImageChops.difference(shared, other).getbbox() is None
            for engine, image in (("chrome",chrome), ("native",shared)):
                text = image.crop((8,8,128,56))
                panel = image.crop((8,64,128,112))
                corners = [text.getpixel(p) for p in ((0,0),(119,0),(119,47),(0,47))]
                print(name, engine, corners)
                blue, white = (25,93,177), (255,255,255)
                changed = [white]*4 if ("--bound" in options) else [blue,white,blue,blue]
                assert corners == (changed if name == "changed" else [white,blue,white,white])
                for rect in [(0,0,22,48),(98,0,120,48)]:
                    assert ImageChops.difference(text.crop(rect),panel.crop(rect)).getbbox() is None
            diff = ImageChops.difference(chrome,shared)
            changed_pixels = sum(n for n, rgb in diff.getcolors(diff.width*diff.height) if rgb != (0,0,0))
            print(name, "RGB differences", changed_pixels, diff.getbbox())
            if "--bound" in options and (name == "changed" or reviewing()):
                compare(chrome, shared, zones[name])
            if ("--strict" in options):
                assert diff.getbbox() is None

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--bound", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-bound-corners" if args.bound else "target/css-text-corners")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        run = hosts.run(args.cli.resolve(), out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:1400])
        verify(mode)
