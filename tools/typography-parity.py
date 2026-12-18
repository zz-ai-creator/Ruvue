"""Compare the independent preset gallery with Chrome. Run after building ruvue-cli."""
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import time

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / "examples/typography"
CLI = ROOT / "target/debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")
OUT = ROOT / "target/typography" / str(time.time_ns())
OUT.mkdir(parents=True)
spec = importlib.util.spec_from_file_location("css", ROOT / "tools/css-parity.py")
css = importlib.util.module_from_spec(spec)
spec.loader.exec_module(css)
css.EVIDENCE = OUT / "references"


def run(command, *args, entry="App.ruvue"):
    result = subprocess.run([CLI, command, EXAMPLE / entry, "--json", *args],
                            capture_output=True, timeout=300)
    if result.returncode:
        raise RuntimeError(result.stdout[-1200:] + result.stderr[-800:])
    return json.loads(result.stdout)


def instance_overrides(engine, scale):
    path = OUT / f"alignment-{engine}-{scale}.png"
    args = ["--theme", "light", "--scale", str(scale), "--engine", engine]
    tree = run("tree", *args, entry="Overrides.ruvue")
    heights = [n["layoutBounds"]["height"] for n in tree["elements"] if n["type"] == "div"]
    assert heights == [40, 20, 20, 20], heights
    run("render", *args, "--output", path, entry="Overrides.ruvue")
    image = Image.open(path).convert("RGB")
    diff = ImageChops.difference(image, Image.new("RGB", image.size, "white"))
    right = diff.crop((0, 60 * scale, image.width, 80 * scale)).getbbox()
    left = diff.crop((0, 80 * scale, image.width, 100 * scale)).getbbox()
    assert right and left and right[0] > 90 * scale and left[2] < 90 * scale


def capture(browser, theme, scale):
    page = browser.new_page(viewport={"width": 480, "height": 540}, device_scale_factor=scale,
                            color_scheme=theme)
    names = re.findall(r'import (\w+) from', (EXAMPLE / "App.ruvue").read_text())
    assert len(names) == len(set(names)) == 17
    presets = (EXAMPLE / "presets.css").read_text().replace(
        '@import "./tokens.css";', (EXAMPLE / "tokens.css").read_text())
    overrides = (EXAMPLE / "overrides.css").read_text().replace(
        ":deep(.selected)", ".selected").replace(":global(.selected)", ".selected")
    markup = "".join(f'<div class="line {n}">{n}</div>' for n in names)
    page.set_content(f"""<!doctype html><style>
    :root {{ color-scheme:{theme} }} body {{ margin:0 }} main {{ height:100vh }}
    {presets} {overrides}</style><main class="page">{markup}</main>
    <script>document.querySelector('.line').onclick=e=>e.target.classList.toggle('selected')</script>""")
    boxes = []
    for state in range(3):
        if state:
            page.locator(".line").first.click()
        css.reference(page, OUT / f"{theme}-{scale}-{state}.png")
        boxes.append(page.locator(".line").evaluate_all("""els=>els.map(e=>{
          const {x,y,width,height}=e.getBoundingClientRect(), s=getComputedStyle(e);
          return {label:e.textContent, bounds:{x,y,width,height},fontSize:parseFloat(s.fontSize),
            fontWeight:Number(s.fontWeight),lineHeight:parseFloat(s.lineHeight),color:s.color}
        })"""))
    page.close()
    return boxes


def plain_control(theme, scale, boxes):
    # Recreate computed values with no components, JS, shared CSS or layers.
    directory = OUT / f"plain-{theme}-{scale}"
    directory.mkdir()
    background = "#ffffff" if theme == "light" else "#181818"
    rows = []
    for b in boxes:
        rgb = re.findall(r"\d+", b["color"])
        ink = "#" + "".join(f"{int(v):02x}" for v in rgb)
        rows.append(f"""<div style="font-family: 'Segoe UI'; font-size: {b['fontSize']}px;
            line-height: {b['lineHeight']}px; font-weight: {b['fontWeight']}; color: {ink}">{b['label']}</div>""")
    entry = directory / "Plain.ruvue"
    entry.write_text(f'<template><window width="480px" height="540px" style="background:{background}">'
                     + "".join(rows) + "</window></template>")
    subprocess.run([CLI, "render", entry, "--theme", theme, "--scale", str(scale),
                    "--output", directory / "plain.png", "--json"], check=True,
                   stdout=subprocess.PIPE, timeout=300)
    return Image.open(directory / "plain.png").convert("RGB")


def compare(theme, scale, engine, boxes, plain):
    folder = OUT / f"{theme}-{scale}-{engine}"
    folder.mkdir()
    args = ["--theme", theme, "--engine", engine, "--scale", str(scale)]
    tree = run("tree", *args)
    (folder / "tree.json").write_text(json.dumps(tree, indent=2))
    nodes = [n for n in tree["elements"] if n["type"] == "text"]
    assert [(n["label"], n["layoutBounds"]) for n in nodes] == [
        (b["label"], b["bounds"]) for b in boxes[0]]
    assert nodes[0]["label"] == "Caption2"
    assert any(n["label"] == "Preview Caption2" and n["role"] == "Button" for n in tree["elements"])
    steps = []
    for state in range(3):
        if state:
            steps.append({"click": "Preview Caption2"})
        if state == 1:
            steps.append({"assertStyle": {"label": "Preview Caption2", "background": "#ddecff"}})
        for b in boxes[state]:
            rgb = re.findall(r"\d+", b["color"])
            steps.append({"assertStyle": {
                "label": b["label"], "fontSize": b["fontSize"], "fontWeight": b["fontWeight"],
                "height": b["lineHeight"], "color": "#" + "".join(f"{int(v):02x}" for v in rgb)
            }})
        steps.append({"screenshot": str(folder / f"{state}.png")})
    plan = folder / "scenario.json"
    plan.write_text(json.dumps(steps))
    result = run("test", *args, "--scenario", plan)
    (folder / "test.json").write_text(json.dumps(result, indent=2))
    assert result["ok"] and all(step["ok"] for step in result["steps"])
    counts = []
    for i in range(3):
        ref = Image.open(OUT / f"{theme}-{scale}-{i}.png").convert("RGB")
        native = Image.open(folder / f"{i}.png").convert("RGB")
        assert ref.size == native.size
        if i != 1:
            assert ImageChops.difference(plain, native).getbbox() is None, "Plain control differs"
        diff = ImageChops.difference(ref, native)
        diff.save(folder / f"delta-{i}.png")
        counts.append(css.changed_pixels(diff))
    return counts


if __name__ == "__main__":
    report = {}
    print(OUT, flush=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="chrome")
        for theme in ["light", "dark"]:
            for scale in [1, 2]:
                reference = capture(browser, theme, scale)
                (OUT / f"{theme}-{scale}.json").write_text(json.dumps(reference, indent=2))
                plain = plain_control(theme, scale, reference[0])
                for engine in ["quickjs", "v8"]:
                    if theme == "light":
                        instance_overrides(engine, scale)
                    key = f"{theme}-{scale}-{engine}"
                    report[key] = compare(theme, scale, engine, reference, plain)
                    print(key, report[key], flush=True)
        browser.close()
    (OUT / "report.json").write_text(json.dumps(report, indent=2))
    if any(any(n) for n in report.values()):
        raise SystemExit("Pixel mismatches")
