"""Compare daisyUI's original floating label in Chrome and both Ruvis hosts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

from PIL import Image, ImageChops, ImageStat
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path)
args = parser.parse_args()
root = Path(__file__).resolve().parent
out = root.parents[1] / "target/css-floating"
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/label.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "09e1a100b5562ae49463f972786816716ef64d3ef076e15576ed07f42fba01a5"
(out / "library.css").write_bytes(sheet)
app = (root / "Floating.rv").read_bytes()
(out / "App.rv").write_bytes(app)
markup = app.decode().split("<template>")[1].split("</template>")[0]
frames = ["base", "focus", "filled", "clear", "empty"]
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": 400, "height": 200})
    page.set_content('<!doctype html><style>' + sheet.decode() + '</style><body style="margin:0">' + markup)
    for name in frames:
        if name in ("focus", "clear"):
            page.keyboard.press("Tab")
            steps.append({"key": "Tab"})
        if name == "filled":
            page.keyboard.type("a")
            steps.append({"type": "a"})
        if name == "clear":
            page.keyboard.press("Backspace")
            steps.append({"key": "Backspace"})
        if name in ("filled", "empty"):
            page.mouse.click(380, 180)
            steps.extend([{"pointerDown": [380, 180]}, {"pointerUp": [380, 180]}])
        steps.append({"advanceMs": 1000})
        visible = name not in ("base", "empty")
        steps.append({"assertStyle": {"label": "Field", "placeholderColor": "#75757500" if visible else "#757575"}})
        steps.append({"screenshot": name + ".png"})
        page.evaluate("""async () => {
          document.body.offsetWidth;
          await Promise.all(document.getAnimations().map(a => a.finished));
        }""")
        hint = page.locator("input").evaluate("el => getComputedStyle(el, '::placeholder').opacity")
        assert hint == str(int(not visible)), (name, hint)
        opacity = page.locator("span").evaluate("el => getComputedStyle(el).opacity")
        assert opacity == str(int(visible)), (name, opacity)
        page.screenshot(path=out / ("chrome-" + name + ".png"))
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
for mode in ("required", "off"):
    run = subprocess.run([args.cli.resolve(), "test", "App.rv", "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:1200])
    for name in frames:
        (out / (mode + "-" + name + ".png")).write_bytes((out / (name + ".png")).read_bytes())
assert (out / "library.css").read_bytes() == sheet

# The label rises above the editor. Keep the hint crop clear of the caret
# and the single typed character. Report geometry without moving either image.
for name in frames:
    reference = Image.open(out / ("chrome-" + name + ".png")).convert("RGB")
    visible = name not in ("base", "empty")
    for mode in ("chrome", "required", "off"):
        image = Image.open(out / (mode + "-" + name + ".png")).convert("RGB")
        label = ImageChops.invert(image.crop((0, 0, 400, 39))).getbbox()
        hint = ImageChops.invert(image.crop((55, 43, 150, 59))).getbbox()
        assert bool(label) == visible and bool(hint) != visible, (mode, name, label, hint)
        error = sum(ImageStat.Stat(ImageChops.difference(image, reference)).mean) / 3
        print(mode, name, "label", label, "hint", hint, "frame MAE", round(error, 4))
