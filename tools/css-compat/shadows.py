"""Check live shadow colors and reset geometry against Chrome."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = '<div class="stage"><div class="box"></div><input type="checkbox" aria-label="Ink"/></div>'
    css = """
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;gap:24px;padding:16px;background:white;color:#195db1}
.box {width:96px;height:48px;background:white;box-shadow:OFFSET,currentColor inset 0 0 0 3px}
.stage:has(:checked) .box {box-shadow:0 0 inset red,OFFSET currentColor;color:#d34125}
""".replace("OFFSET", "0 0 0 4px" if ("--spread" in options) else "-4px 0")
    (out / "App.rv").write_text(
        '<template><window width="200px" height="140px">' +
        markup.replace('<input ', '<input v-model="state" ') +
        '</window></template><script lang="rust">type State=bool;</script><style>' +
        css + '</style>', encoding="utf8")
    steps = []
    frames = ["base", "changed", "reset"]
    with page_for(browser, 200, 140) as page:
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
            actual = Image.open(out / (name + ".png")).convert("RGB")
            actual.save(out / (mode + "-" + name + ".png"))
            expected = reference_rgb(out / ("chrome-" + name + ".png"))
            color = (211, 65, 37) if name == "changed" else (25, 93, 177)
            assert expected.getpixel((14, 32)) == color
            assert expected.getpixel((17, 32)) == ((255, 255, 255) if name == "changed" else color)
            # Full box plus its outer spread, above the native checkbox.
            delta = ImageChops.difference(actual, expected).crop((12, 12, 116, 68))
            changed = sum(count for count, rgb in delta.getcolors(104 * 56) if any(rgb))
            print(mode, name, changed, delta.getbbox())
            if changed:
                mismatches.append((mode, name, changed))
        assert not mismatches, mismatches

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--spread", action="store_true")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-spread" if args.spread else "target/css-shadows")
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
