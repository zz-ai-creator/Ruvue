"""Compare shorthand, longhands and a control with Chrome and native text rasterization."""
import argparse
from pathlib import Path
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from native_hosts import NativeHosts

import sys
import json

def prepare(browser, out, options):
    markup = """<div class="stage">
<text class="short">Type 123</text>
<text class="long">Type 123</text>
<text class="control">Type 123</text>
</div>"""
    css = """body {margin:0}
.stage {display:flex;flex-direction:column;width:320px;height:180px;background:white;font-size:16px}
text {display:block;box-sizing:border-box;width:320px;height:60px;letter-spacing:1px;color:black;font-family:Arial}
.short {padding-left:1em;--face:Arial,sans-serif;font:italic bold 150%/1.5em var(--face)}
.long {padding-left:24px;font-size:24px;font-style:italic;font-weight:700;font-family:Arial,sans-serif;line-height:36px}
.control {padding-left:24px;font-size:24px;line-height:36px}
"""
    (out / "App.rv").write_text('<template><window width="320px" height="180px">'+markup+
        '</window></template><script lang="rust">type State=bool;</script><style>'+css+'</style>',encoding="utf8")

    def check(name,path):
        image=Image.open(path).convert("RGB")
        short,longhand,control=[image.crop((0,y,320,y+60)) for y in range(0,180,60)]
        assert ImageChops.difference(control,longhand).getbbox(), name
        assert not ImageChops.difference(short,longhand).getbbox(), name
        print(name,"shorthand matches longhands; negative control differs")

    with page_for(browser, 320, 180) as page:
        page.set_content("<!doctype html><style>"+css+"</style>"+markup)
        page.screenshot(path=out/"chrome.png")
    check("Chrome",out/"chrome.png")
    path = out / "actual.png"
    steps = [{"screenshot": str(path)}]

    def verify(mode):
        check(mode,path.replace(out/f"{mode}.png"))

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-font-shorthand"
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        result=hosts.run(args.cli.resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1600])
        verify(mode)
