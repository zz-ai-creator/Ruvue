"""Prepare unmodified distribution files and optionally compare native frames with Chrome."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parent
SUITE = ROOT.parents[1] / "tools/css-compat"
import sys
sys.path.insert(0, str(SUITE))
import browser_case

OUT = ROOT / "results"
PAGES = {"Tailwind": 5, "Daisy": 6, "Bulma": 3, "Bootstrap": 4, "Pico": 2, "Pure": 1}
TAILWIND = "671590e9f54e1c1b0812ce8c40b455a55e794a06dd9c3c607e1e778d7ecd1ca3"


def prepare():
    samples = json.loads((SUITE / "samples.json").read_bytes())
    vendor = ROOT / "vendor"
    vendor.mkdir(exist_ok=True)
    for name, index in PAGES.items():
        sample = samples[index - 1]
        if name == "Tailwind":
            sample = dict(file="output-gallery.css", sha256=TAILWIND)
        css = (SUITE / sample["file"]).read_bytes()
        if hashlib.sha256(css).hexdigest() != sample["sha256"]:
            raise ValueError("Review changed distribution before updating digest: " + name)
        (vendor / (name + ".css")).write_bytes(css)


def compare(cli, browser, name):
    from PIL import Image, ImageChops, ImageStat

    folder = OUT / name
    folder.mkdir(parents=True, exist_ok=True)
    app = ROOT / (name + ".rv")
    src = app.read_text(encoding="utf8")
    template = re.search(r"<template\b[^>]*>(.*?)</template>", src, re.DOTALL)
    if not template:
        raise ValueError(f"Missing gallery template in {app}")
    markup = template.group(1)
    styles = re.findall(r'<style src="([^"]+)"></style>', src)
    html = '<!doctype html><meta charset="utf-8"><base href="../../">'
    html += ''.join(f'<link rel="stylesheet" href="{s}">' for s in styles)
    html += '<style>body{margin:0}</style>' + markup
    reference = folder / "reference.html"
    reference.write_text(html, encoding="utf8")
    for state in ("base", "focus", "settled"):
        (folder / (state + ".png")).unlink(missing_ok=True)
    result = subprocess.run([cli, "test", app, "--engine", "native", "--scenario",
                             ROOT / "smoke.json", "--json"], cwd=folder, capture_output=True, timeout=480)
    (folder / "native.log").write_bytes(result.stderr)
    (folder / "native.json").write_bytes(result.stdout)
    if result.returncode or not json.loads(result.stdout)["ok"]:
        raise RuntimeError(name + " failed, inspect " + str(folder / "native.json"))
    page = browser_case.configure(browser.new_page(viewport={"width": 840, "height": 480}, device_scale_factor=1))
    page.goto(reference.as_uri())
    page.evaluate("document.fonts.ready")
    if browser_case.local_warp():
        browser_case.check_arial_text(page, ".exhibit-label, .exhibit-name, .exhibit-version, .exhibit-index, .exhibit-row button, .exhibit-row .badge")
    if page.locator("link").evaluate_all("xs => xs.filter(x => x.sheet).length") != len(styles):
        raise RuntimeError("Missing stylesheet in Chrome")
    for state in ("base", "focus"):
        if state == "focus":
            page.keyboard.press("Tab")
        path = folder / ("chrome-" + state + ".png")
        page.screenshot(path=path, animations="disabled")
        native = Image.open(folder / (state + ".png")).convert("RGB")
        chrome = Image.open(path).convert("RGB")
        if chrome.size != native.size:
            raise ValueError("Viewport mismatch")
        diff = ImageChops.difference(chrome, native)
        diff.save(folder / ("diff-" + state + ".png"))
        mae = sum(ImageStat.Stat(diff).mean) / 3
        # Whole-frame averages dilute small layout errors. Report each row
        # at its original browser coordinates, without realigning the images.
        row_errors = {}
        for row in page.locator(".exhibit-row").all():
            box = row.bounding_box()
            rect = tuple(round(box[k] + delta) for k, delta in (
                ("x", 0), ("y", 0), ("x", box["width"]), ("y", box["height"])))
            label = row.locator(".exhibit-label").inner_text()
            row_errors[label] = round(sum(ImageStat.Stat(diff.crop(rect)).mean) / 3, 3)
        result = dict(library=name, state=state, mae=round(mae, 3), within_mae=mae <= 1.5,
                      row_mae=row_errors)
        if state == "focus":
            # Chromium fast-forwards finite animations. Retain the original
            # immediate comparison and also check the native settled state.
            settled = Image.open(folder / "settled.png").convert("RGB")
            if settled.size != chrome.size:
                raise ValueError("Settled viewport mismatch")
            delta = ImageChops.difference(chrome, settled)
            delta.save(folder / "diff-settled.png")
            error = sum(ImageStat.Stat(delta).mean) / 3
            result.update(settled_mae=round(error, 3), settled_pass=error <= 1.5)
        yield result, (chrome, native, diff)
    page.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    prepare()
    if not args.cli:
        return
    from PIL import Image, ImageDraw
    from playwright.sync_api import sync_playwright

    OUT.mkdir(exist_ok=True)
    for artifact in ("comparison.png", "summary.json"):
        (OUT / artifact).unlink(missing_ok=True)
    rows = []
    report = Image.new("RGB", (1560, 48 + len(PAGES) * 2 * 336), "#eef2f7")
    draw = ImageDraw.Draw(report)
    for i, title in enumerate(("Chrome", "Ruvue / Ruvis", "Absolute difference")):
        draw.text((14 + i * 520, 13), title, fill="#152337", font_size=20)
    with sync_playwright() as pw:
        browser = browser_case.launch(pw, args.browser)
        for name in PAGES:
            for row, frames in compare(args.cli.resolve(), browser, name):
                print(row, flush=True)
                y = 48 + len(rows) * 336
                metrics = "     ".join(f"{key} {value:.3f}" for key, value in row["row_mae"].items())
                draw.text((14, y), f"{name}   /   {row['state']}    MAE {row['mae']:.3f}         {metrics}",
                          fill="#152337", font_size=16)
                for col, frame in enumerate(frames):
                    report.paste(frame.resize((490, 280)), (14 + col * 520, y + 28))
                rows.append(row)
        browser.close()
    report.save(OUT / "comparison.png")
    (OUT / "summary.json").write_text(json.dumps(rows, indent=2), encoding="utf8")
    failures = [r["library"] + "-" + r["state"] for r in rows if not r["within_mae"]]
    failures.extend(r["library"] + "-settled" for r in rows if not r.get("settled_pass", True))
    if failures:
        raise SystemExit("Gallery frames above MAE 1.5: " + ", ".join(failures))


if __name__ == "__main__":
    main()
