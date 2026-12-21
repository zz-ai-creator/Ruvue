"""Compare three 96px regions before, during and after a checkbox toggle."""
import argparse
import json
from pathlib import Path

from native_hosts import NativeHosts
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

def native_source(markup, css, scripted=False, external=False):
    script = '<script lang="rust">type State=bool;</script>'
    if scripted:
        script = '<script setup lang="ts">const state=ref(false)</script>'
    style = '<style src="style.css"></style>' if external else '<style>' + css + '</style>'
    return (
        '<template><window width="320px" height="140px">' +
        markup.replace('<input ', '<input v-model="state" ') +
        '</window></template>' + script + style)


def browser_source(markup, css):
    return "<!doctype html><style>" + css + "</style>" + markup


def compare(folder, markup, css, *, blur=False, check_layout=None, external=False):
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)

    parser.add_argument("--script", action="store_true")
    args = parser.parse_args()
    if args.script:
        folder += "-script"
    out = Path(__file__).resolve().parents[2] / folder
    out.mkdir(exist_ok=True, parents=True)
    if external:
        (out / "style.css").write_text(css, encoding="utf8")
    (out / "App.rv").write_text(native_source(markup, css, args.script, external), encoding="utf8")
    steps = []
    frames = ["base", "changed", "reset"]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(viewport={"width": 320, "height": 140})
        page.set_content(browser_source(markup, css))
        for name in frames:
            if name == "changed":
                page.keyboard.press("Tab")
                steps.append({"key": "Tab"})
            if name != "base":
                page.keyboard.press("Space")
                steps.append({"key": "Space"})
            page.screenshot(path=out / ("chrome-" + name + ".png"))
            steps.append({"screenshot": str(out / (name + ".png"))})
        browser.close()
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    mismatches = []
    for mode in ("required", "off"):
        for name in frames:
            (out / (name + ".png")).unlink(missing_ok=True)
        result = hosts.run(args.cli.resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1800])
        for name in frames:
            image = Image.open(out / f"{name}.png").convert("RGB")
            image.save(out / f"{mode}-{name}.png")
            if mode == "off":
                other = Image.open(out / f"required-{name}.png").convert("RGB")
                assert ImageChops.difference(image, other).getbbox() is None
            expected = Image.open(out / f"chrome-{name}.png").convert("RGB")
            if check_layout:
                check_layout(name, expected)
                check_layout(name, image)
                print(mode, name, "wrap and logical clipping passed")
                continue
            for index in range(3):
                x = index * 104
                delta = ImageChops.difference(image, expected).crop((x, 0, x+96, 96))
                counts = delta.getcolors(96 * 96)
                changed = sum(n for n, color in counts if any(color))
                mae = sum(n * sum(color) for n, color in counts) / (96 * 96 * 3)
                print(mode, name, index, changed, round(mae, 4), delta.getbbox())
                if blur and name != "changed" and index < 2:
                    # Compare behavior at the discontinuity. Record every pixel deviation.
                    for frame in (image, expected):
                        left, right = (frame.getpixel((x+p, 48))[0] for p in (47, 48))
                        assert 0 < left < right < 255, (mode, name, index, left, right)
                elif changed:
                    mismatches.append((mode, name, index, changed, mae))
    assert not mismatches, mismatches
