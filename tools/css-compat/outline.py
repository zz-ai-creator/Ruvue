"""Compare text and panel outlines before, during and after a state change."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = '<div class="stage"><span class="box">Hi</span><div class="box"></div><input type="checkbox" aria-label="Ink"/></div>'
    css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:20px;padding:12px;background:white}
.box {width:120px;height:40px;outline:#195db1 solid 3px;outline-offset:2px;color:white}
.stage:has(:checked) span {outline:0}
.stage:has(:checked) div {outline:solid;outline-width:2px;color:#d40042;outline-offset:-2px}
"""
    template = markup.replace('<input ', '<input v-model="state" ')
    script = ('<script lang="rust">struct State {state:bool} fn init()->State {State{state:false}} impl State {}</script>' if ("--script" in options)
              else '<script lang="rust">type State=bool;</script>')
    (out / "App.rv").write_text(
        '<template><window width="200px" height="180px">' + template +
        '</window></template>' + script + '<style>' +
        css + '</style>', encoding="utf8")
    steps = []
    frames = ["base", "changed", "reset"]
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
            steps.append({"screenshot": str(out / (name + ".png"))})

    def verify(mode):
        for name in frames:
            chrome = reference_rgb(out / ("chrome-" + name + ".png"))
            shared = Image.open(out / (name + ".png")).convert("RGB")
            shared.save(out / (mode + "-" + name + ".png"))
            if mode == "off":
                other = Image.open(out / ("required-" + name + ".png")).convert("RGB")
                assert ImageChops.difference(shared, other).getbbox() is None
            # Compare the full outline region, excluding only the platform checkbox.
            region = (0, 0, 200, 124)
            delta = ImageChops.difference(chrome.crop(region), shared.crop(region))
            print(name, "outline RGB delta bounds", delta.getbbox())
            assert delta.getbbox() is None
            for image in (chrome, shared):
                assert image.getpixel((8, 30)) == ((255,255,255) if name == "changed" else (25,93,177))
                assert image.getpixel((12, 90)) == ((212,0,66) if name == "changed" else (255,255,255))

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--script", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-outline-script" if args.script else "target/css-outline")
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
