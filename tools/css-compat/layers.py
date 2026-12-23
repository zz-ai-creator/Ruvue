"""Check software layer geometry, child masking and reset against Chrome."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = """<div class="stage"><div class="row"><div class="angle"></div><div class="ellipse"></div><div class="mask"><div class="child"></div></div></div><input type="checkbox" aria-label="Toggle"/></div>"""
    css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:12px;background:white;color:#0000ff}
.row {display:flex;gap:8px}
.angle,.ellipse,.mask {width:96px;height:96px;background-color:#195db1}
.angle {background-image:conic-gradient(from 90deg,red,currentColor 50%,red)}
.ellipse {background-image:radial-gradient(ellipse 45% 35% at 40% 60%,white,black)}
.mask {mask-image:radial-gradient(ellipse 50% 40%,black 25%,transparent 90%)}
.child {width:96px;height:48px;background:#e02919}
.stage:has(:checked) .row div {background-image:none;mask-image:none}
"""
    if ("--paired" in options):
        css += """
.angle {background-image:conic-gradient(red 0deg 60deg,currentColor 120deg 240deg,red 300deg 360deg)}
.ellipse {background-image:radial-gradient(ellipse 45% 35% at 40% 60%,white 0% 20%,black 80% 100%)}
.mask {mask-image:linear-gradient(to right,black 0% 25%,transparent 75% 100%)}
"""
    (out / "App.rv").write_text(
        '<template><window width="320px" height="140px">' +
        markup.replace('<input ', '<input v-model="state" ') +
        '</window></template><script lang="rust">type State=bool;</script><style>' +
        css + '</style>', encoding="utf8")
    steps = []
    frames = ["base", "changed", "reset"]
    with page_for(browser, 320, 140) as page:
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
        mismatches = []
        for name in frames:
            image = Image.open(out / f"{name}.png").convert("RGB")
            image.save(out / f"{mode}-{name}.png")
            if mode == "off":
                other = Image.open(out / f"required-{name}.png").convert("RGB")
                assert ImageChops.difference(image, other).getbbox() is None
            expected = reference_rgb(out / f"chrome-{name}.png")
            # The two gutters and trailing space must stay clear even when the
            # panel allows children to overflow. Compare outside the sampled boxes.
            for x, right in ((96, 104), (200, 208), (304, 320)):
                area = (x, 0, right, 96)
                assert ImageChops.difference(image.crop(area), expected.crop(area)).getbbox() is None, (mode, name, area)
            for index in range(3):
                x = index * 104
                delta = ImageChops.difference(image, expected).crop((x, 0, x+96, 96))
                counts = delta.getcolors(96 * 96)
                changed = sum(n for n, color in counts if any(color))
                mae = sum(n * sum(color) for n, color in counts) / (96 * 96 * 3)
                print(mode, name, index, changed, round(mae, 4), delta.getbbox())
                peak = max(high for _, high in delta.getextrema())
                if changed and (("--strict" in options) or name == "changed" or peak > 1):
                    mismatches.append((mode, name, index, changed, mae))
        assert not mismatches, mismatches

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--paired",action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-paired-stops" if args.paired else "target/css-layers")
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        result = hosts.run(args.cli.resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1800])
        verify(mode)
