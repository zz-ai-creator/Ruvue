"""Compare daisyUI's original filter reset button in Chrome and both Ruvis hosts."""
import argparse
import hashlib
import json
from pathlib import Path
from native_hosts import NativeHosts

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path)
parser.add_argument("--out", type=Path)
args = parser.parse_args()
root = Path(__file__).resolve().parent
out = args.out.resolve() if args.out else root.parents[1] / "target/css-filter"
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/filter.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "81920e5e761123f9acb0d986333a264d5e1784ab9926102d412865a3f9183e93"
(out / "library.css").write_bytes(sheet)
app = (root / "Filter.rv").read_bytes()
(out / "App.rv").write_bytes(app)
markup = app.decode().split("<template>")[1].split("</template>")[0]
frames = ["empty", "selected", "cleared"]
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": 400, "height": 200})
    page.set_content('<!doctype html><style>' + sheet.decode() + '</style><body style="margin:0">' + markup)
    for name in frames:
        if name != "empty":
            if name == "selected":
                page.keyboard.press("Tab")
                steps.append({"key": "Tab"})
            page.keyboard.press("Space")
            steps.append({"key": "Space"})
        steps.extend([{"advanceMs": 1000}, {"screenshot": str(out / (name + ".png"))}])
        page.screenshot(path=out / ("chrome-" + name + ".png"), animations="disabled")
        assert page.locator("button").is_visible() == (name == "selected")
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
failures = []
hosts = NativeHosts()
for mode in ("required", "off"):
    for name in frames:
        (out / (name + ".png")).unlink(missing_ok=True)
    run = hosts.run(args.cli.resolve(), out, mode)
    (out / (mode + ".log")).write_bytes(run.stdout + run.stderr)
    if run.returncode:
        failures.append((mode, (run.stdout + run.stderr)[:1200]))
        continue
    for name in frames:
        (out / (mode + "-" + name + ".png")).write_bytes((out / (name + ".png")).read_bytes())
assert (out / "library.css").read_bytes() == sheet
if failures:
    raise RuntimeError(failures)

# A fixed author paint identifies the reset control without overriding its
# visibility, scale, width, positioning or opacity from the imported sheet.
report = {}
for name in frames:
    images = {}
    for host in ("chrome", "required", "off"):
        image = Image.open(out / (host + "-" + name + ".png")).convert("RGB")
        assert image.size == (400, 200)
        images[host] = image
        pixels = sum(n for n, rgb in image.getcolors(80000) if rgb == (181, 23, 129))
        print(host, name, pixels)
        assert (pixels > 0) == (name == "selected"), (host, name, pixels)
    assert images["required"].tobytes() == images["off"].tobytes(), name
    delta = ImageChops.difference(images["chrome"], images["required"])
    changed = sum(n for n, rgb in delta.getcolors(80000) if any(rgb))
    report[name] = dict(changed=changed, peak=max(hi for _, hi in delta.getextrema()),
                        bbox=delta.getbbox())
    print(name, report[name])
(out / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf8")
