"""Verify placeholder paint separately from the editor foreground in Chrome and both hosts."""
import argparse
import hashlib
import json
from pathlib import Path
from native_hosts import NativeHosts
import subprocess

from PIL import Image, ImageChops, ImageStat
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path)
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / "target/css-placeholder"
out.mkdir(exist_ok=True, parents=True)
markup = """<input class="field" placeholder="MMMM" aria-label="Field" v-model="state"/>"""
css = """body {margin:0;background:white;}
.field {appearance:none;width:260px;height:68px;box-sizing:border-box;
 padding:8px;border:0;outline:0;background:white;font-family:Arial;font-size:36px;
 font-weight:700;--ink:blue;color:var(--ink);}
.field::placeholder {opacity:50%;color:currentColor;}
.field:focus::placeholder {--ink:red;color:var(--ink)!important;opacity:1;}
"""
(out / "App.rv").write_text(
    '<template><window width="320px" height="160px">' + markup +
    '</window></template><script lang="rust">type State=String;</script>'
    '<style src="library.css"></style>', encoding="utf8")
(out / "library.css").write_text(css, encoding="utf8")
frames = ["base", "focus", "typed", "clear", "blur"]
steps = []
for name in frames:
    if name == "focus":
        steps.extend([{"key": "Tab"}, {"assertFocused": "Field"}])
    elif name == "typed":
        steps.append({"type": "MMMM"})
    elif name == "clear":
        steps.extend([{"key": "Backspace"}] * 4)
    elif name == "blur":
        steps.extend([{"pointerDown": [300, 140]}, {"pointerUp": [300, 140]}])
    hint = "#0000ff80" if name in ("base", "blur") else "#ff0000"
    steps.append({"assertStyle": {"label": "Field", "color": "#0000ff", "placeholderColor": hint}})
    steps.append({"screenshot": name + ".png"})


def verify(out, markup, css):
    print(out.name)
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(viewport=dict(width=320, height=160), device_scale_factor=1)
        page.set_content("<!DOCTYPE html><style>" + css + "</style>" + markup)
        for name in frames:
            if name == "focus":
                page.keyboard.press("Tab")
            elif name == "typed":
                page.keyboard.type("MMMM")
            elif name == "clear":
                for _ in range(4):
                    page.keyboard.press("Backspace")
            elif name == "blur":
                page.mouse.click(300, 140)
            page.screenshot(path=out / ("chrome-" + name + ".png"))
        browser.close()
    hosts = NativeHosts()
    for mode in ("required", "off"):
        run = hosts.run(args.cli.resolve(), out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:2000])
        for name in frames:
            (out / (mode + "-" + name + ".png")).write_bytes((out / (name + ".png")).read_bytes())

    crops = {}
    for mode in ("chrome", "required", "off"):
        for name in frames:
            image = Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
            # Sample the glyph interiors away from the caret and the control edges.
            crop = image.crop((20, 8, 120, 60))
            crops[mode, name] = crop
            colors = crop.getcolors(crop.width * crop.height)
            count, dominant = max((n, rgb) for n, rgb in colors if rgb != (255, 255, 255))
            expected = {"base": (127, 127, 255), "focus": (255, 0, 0), "typed": (0, 0, 255),
                        "clear": (255, 0, 0), "blur": (127, 127, 255)}[name]
            assert dominant == expected and count > 0, (mode, name, dominant, expected)
            print(mode, name, dominant, count, ImageChops.invert(crop).getbbox())
    for name in frames:
        actual = crops["required", name]
        assert actual.tobytes() == crops["off", name].tobytes(), name
        diff = ImageChops.difference(actual, crops["chrome", name])
        print(name, "text crop MAE", round(sum(ImageStat.Stat(diff).mean) / 3, 4))


verify(out, markup, css)

# Chrome implements the WebKit spelling. Test its interaction with the
# unprefixed cascade without changing any official stylesheet.
for spelling in ("-webkit-input-placeholder", "-moz-placeholder", "-ms-input-placeholder"):
    alias = out / spelling
    alias.mkdir(exist_ok=True)
    (alias / "App.rv").write_bytes((out / "App.rv").read_bytes())
    alias_css = css.split(".field::placeholder")[0] + f"""
.field::{spelling} {{opacity:50%;color:currentColor;}}
.field {{ &:focus::{spelling} {{--ink:red;color:var(--ink)!important;opacity:1;}} }}
.field:focus::placeholder {{color:green;}}
"""
    (alias / "library.css").write_text(alias_css, encoding="utf8")
    # Other engines' aliases use the equivalent standard rule as the Chrome oracle.
    browser_css = alias_css if spelling == "-webkit-input-placeholder" else css
    verify(alias, markup, browser_css)
    for mode in ("required", "off"):
        for name in frames:
            filename = mode + "-" + name + ".png"
            with Image.open(out / filename) as standard, Image.open(alias / filename) as actual:
                assert standard.size == actual.size
                assert standard.convert("RGB").tobytes() == actual.convert("RGB").tobytes(), (spelling, filename)

# Keep the hand-written cascade and the official build in separate directories.
root = Path(__file__).resolve().parent
official = out / "tailwind"
official.mkdir(exist_ok=True)
sheet = official / "library.css"
subprocess.run(["node", "node_modules/@tailwindcss/cli/dist/index.mjs",
                "-i", "placeholder.css", "-o", sheet], cwd=root, check=True)
digest = "3d9188f6335ff24f9eea5d541f772918700d7f1bcdf1cae583e4df50cb6f9f67"
assert hashlib.sha256(sheet.read_bytes()).hexdigest() == digest
app = (root / "Placeholder.rv").read_bytes()
(official / "App.rv").write_bytes(app)
markup = app.decode().split("<template>")[1].split("</template>")[0]
verify(official, markup, sheet.read_text(encoding="utf8"))
assert hashlib.sha256(sheet.read_bytes()).hexdigest() == digest
