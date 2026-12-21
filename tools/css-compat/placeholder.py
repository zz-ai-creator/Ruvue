"""Verify placeholder paint separately from the editor foreground in Chrome and both hosts."""
import argparse
import hashlib
import json
from pathlib import Path
from native_hosts import NativeHosts
import subprocess

from PIL import Image, ImageChops, ImageStat
from browser_case import chrome, page_for

markup = """<input class="field" placeholder="MMMM" aria-label="Field" v-model="state"/>"""
css = """body {margin:0;background:white;}
.field {appearance:none;width:260px;height:68px;box-sizing:border-box;
 padding:8px;border:0;outline:0;background:white;font-family:Arial;font-size:36px;
 font-weight:700;--ink:blue;color:var(--ink);}
.field::placeholder {opacity:50%;color:currentColor;}
.field:focus::placeholder {--ink:red;color:var(--ink)!important;opacity:1;}
"""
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


SPELLINGS = ("-webkit-input-placeholder", "-moz-placeholder", "-ms-input-placeholder")


def prepare(browser, out, slot):
    root = Path(__file__).resolve().parent
    sheet = out / "library.css"
    if slot == "tailwind":
        subprocess.run(["node", "node_modules/@tailwindcss/cli/dist/index.mjs",
                        "-i", "placeholder.css", "-o", sheet], cwd=root, check=True)
        digest = "3d9188f6335ff24f9eea5d541f772918700d7f1bcdf1cae583e4df50cb6f9f67"
        assert hashlib.sha256(sheet.read_bytes()).hexdigest() == digest
        app = (root / "Placeholder.rv").read_bytes()
        (out / "App.rv").write_bytes(app)
        html = app.decode().split("<template>")[1].split("</template>")[0]
        style = sheet.read_text(encoding="utf8")
    else:
        html, style = markup, css
        (out / "App.rv").write_text(
            '<template><window width="320px" height="160px">' + markup +
            '</window></template><script lang="rust">type State=String;</script>'
            '<style src="library.css"></style>', encoding="utf8")
        (out / "library.css").write_text(css, encoding="utf8")
        if slot != "standard":
            assert slot in SPELLINGS
            spelling = slot
            alias_css = css.split(".field::placeholder")[0] + f"""
.field::{spelling} {{opacity:50%;color:currentColor;}}
.field {{ &:focus::{spelling} {{--ink:red;color:var(--ink)!important;opacity:1;}} }}
.field:focus::placeholder {{color:green;}}
"""
            sheet.write_text(alias_css, encoding="utf8")
            if spelling == "-webkit-input-placeholder":
                style = alias_css
    with page_for(browser, 320, 160) as page:
        page.set_content("<!DOCTYPE html><style>" + style + "</style>" + html)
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

    def verify(tag):
        for name in frames:
            (out / (name + ".png")).replace(out / f"{tag}-{name}.png")
        if slot == "tailwind":
            assert hashlib.sha256(sheet.read_bytes()).hexdigest() == digest
        crops = {}
        for mode in ("chrome", tag):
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
            actual = crops[tag, name]
            if tag == "off":
                with Image.open(out / f"required-{name}.png") as other:
                    assert actual.tobytes() == other.convert("RGB").crop((20,8,120,60)).tobytes(), name
            diff = ImageChops.difference(actual, crops["chrome", name])
            print(name, "text crop MAE", round(sum(ImageStat.Stat(diff).mean) / 3, 4))

    actions = [{"screenshot": str(out / step["screenshot"])} if "screenshot" in step else step for step in steps]
    return actions, verify


def compare_aliases(root, mode):
    for spelling in SPELLINGS:
        for name in frames:
            filename = f"{mode}-{name}.png"
            with Image.open(root / "standard" / filename) as standard, Image.open(root / spelling / filename) as actual:
                assert standard.size == actual.size
                assert standard.convert("RGB").tobytes() == actual.convert("RGB").tobytes(), (spelling, filename)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    args = parser.parse_args()
    folder = Path(__file__).resolve().parents[2] / "target/css-placeholder"
    with chrome(args.browser) as browser:
        for key in ("standard", *SPELLINGS, "tailwind"):
            out = folder / key
            out.mkdir(exist_ok=True, parents=True)
            actions, verify = prepare(browser, out, key)
            (out / "steps.json").write_text(json.dumps(actions), encoding="utf8")
            hosts = NativeHosts()
            for mode in ("required", "off"):
                hosts.run(args.cli.resolve(), out, mode).check_returncode()
                verify(mode)
    for mode in ("required", "off"):
        compare_aliases(folder, mode)
