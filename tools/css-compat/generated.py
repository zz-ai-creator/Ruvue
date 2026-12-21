"""Exercise decorative boxes, generated labels and structural selectors on both hosts."""
import argparse
import io
import json
from pathlib import Path
from native_hosts import NativeHosts

from PIL import Image, ImageChops
from browser_case import chrome, page_for

import sys


def prepare(browser, out, options):
    markup = """<div class="box"><button class="probe">Probe</button></div>
<div class="caption" data-label="Label"></div>
<div class="stripe"></div>"""
    css = """body {margin:0}
.box,.caption {display:flex;align-items:flex-start;width:320px;height:64px;}
.box:before {content:"";width:32px;height:24px;background:red;}
.box::after {content:"";width:24px;height:24px;background:blue;}
.box:focus-within::before {content:none;}
.probe {box-sizing:border-box;width:40px;height:40px;}
.probe:first-child {width:72px;}
.probe:last-child {height:32px;}
.probe:nth-child(2) {width:96px;}
.caption {font-family:Arial;font-size:16px;line-height:20px;}
.caption::before {content:attr(data-label);color:red;}
.caption::after {content:"End";color:blue;}
.stripe {display:flex;width:240px;height:24px;}
.stripe { .caption + &::before {content:"";width:16px;height:16px;background:lime;} }
.box { &:focus-within ~ .stripe:not(:nth-child(2))::after {
  content:"";width:32px;height:16px;background:magenta;
} }
"""
    (out / "App.rv").write_text(
        '<template><window width="320px" height="160px">' + markup +
        '</window></template><style src="library.css"></style>', encoding="utf8")
    (out / "library.css").write_text(css, encoding="utf8")
    steps = []
    for name in ("base", "focus", "blur"):
        if name == "focus":
            steps.extend([{"key":"Tab"}, {"assertFocused":"Probe"}])
        elif name == "blur":
            steps.extend([{"pointerDown":[300,140]}, {"pointerUp":[300,140]}])
        steps.extend([{"assertBounds":{"label":"Probe","width":72,"height":32,"tolerance":0}},
                      {"screenshot":str(out/(name+".png"))}])
    reference = {}
    with page_for(browser, 320, 160) as page:
        page.set_content("<!DOCTYPE html><style>" + css + "</style>" + markup)
        for name in ("base", "focus", "blur"):
            if name == "focus":
                page.keyboard.press("Tab")
            if name == "blur":
                page.mouse.click(300,140)
            reference[name] = Image.open(io.BytesIO(page.screenshot(path=out/("chrome-"+name+".png")))).convert("RGB")


    def mask(image, color, bounds=(0,0,320,64)):
        area = image.crop(bounds)
        return bytes(area.getpixel((x,y)) == color for y in range(area.height) for x in range(area.width))



    def verify(mode):
        for name, expected in reference.items():
            actual = Image.open(out/(name+".png")).convert("RGB")
            actual.save(out/(mode+"-"+name+".png"))
            for color in ((255,0,0),(0,0,255)):
                assert mask(actual,color) == mask(expected,color), (mode,name,color)
            for color, pixels in [((0,255,0), 256), ((255,0,255), 512 if name == "focus" else 0)]:
                area = (0,128,320,160)
                ref = mask(expected, color, area)
                assert sum(ref) == pixels, (name, color, sum(ref))
                assert mask(actual, color, area) == ref, (mode, name, color)
            red, green, blue = actual.crop((0,64,320,128)).split()
            assert ImageChops.subtract(red,blue).getbbox() and ImageChops.subtract(blue,red).getbbox()
            print(mode,name,"exact decorative fill masks, element bounds and both label inks passed")

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-generated"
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
            raise RuntimeError((run.stdout + run.stderr)[:1800])
        verify(mode)
