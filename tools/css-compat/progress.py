"""Measure original daisyUI progress fill separately from progress selector state."""
from pathlib import Path
import hashlib
import json
import sys
import subprocess

from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent


def check_diagnostics(cli, out):
    sheet = (out / "progress.css").read_bytes()
    check = subprocess.run([cli, "check", "Waiting.rv"],
                           cwd=out, capture_output=True, check=True)
    at = sheet.rindex(b"background-position-x:")
    assert b"progress.css:" + str(at).encode() + b": skipped declaration: Unsupported keyframe property background-position-x" in check.stderr


def prepare(browser, out, options):
    sheet = (root / "node_modules/daisyui/components/progress.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == "449727edbaf2e95a4facb1bdf4db1d1a8d42ff210d133396f78164d3045d817c"
    (out / "progress.css").write_bytes(sheet)
    markup = """<div class="comparison-root">
<div class="stage">
  <progress class="progress progress-primary" aria-label="Zero" value="0" max="100"></progress>
  <progress class="progress progress-primary" aria-label="Half" value="50" max="100"></progress>
  <progress class="progress progress-primary" aria-label="Full" value="100" max="100"></progress>
</div>
</div>"""
    css = """:root {--color-primary:#be2353;--color-base-content:black;--radius-box:0px;}
body {margin:0}
.stage {width:160px;display:flex;flex-direction:column;gap:16px;}
"""
    (out / "App.rv").write_text(f'<template width="320px" height="200px">{markup}</template><style src="progress.css"></style><style>{css}</style>', encoding="utf8")
    # The same original sheet also contains an unsupported animation channel.
    # Import must keep the diagnostic without dropping the entire stylesheet.
    (out / "Waiting.rv").write_text(
        '<template width="320px" height="200px">'
        '<progress class="progress" aria-label="Waiting"></progress></template>'
        '<style src="progress.css"></style>', encoding="utf8")
    with page_for(browser, 320, 200) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        page.screenshot(path=out / "chrome.png", animations="disabled")
    steps = [{"advanceMs": 1000}, {"screenshot": str(out / "native.png")}]

    def verify(tag):
        image = Image.open(out / "native.png").convert("RGB")
        image.save(out / (tag + ".png"))
        chrome = reference_rgb(out / "chrome.png")
        if tag == "off":
            assert ImageChops.difference(Image.open(out / "required.png").convert("RGB"), image).getbbox() is None
        assert (out / "progress.css").read_bytes() == sheet
        for mode, image in zip(("chrome", tag), [chrome, image], strict=True):
            counts = [sum(n for n,c in image.crop((0,y,320,y+8)).getcolors(2560) if c==(190,35,83))
                      for y in (0,24,48)]
            print(mode, counts, flush=True)
            assert counts == [0, 640, 1280]
        diff = ImageChops.difference(chrome, image)
        print("RGB mismatch", sum(n for n,c in diff.getcolors(64000) if c!=(0,0,0)), diff.getbbox())
        # Compare the track independently of the value pseudo-element. Derive
        # the foreground mask from the browser, never from native output.
        mask = Image.new("L", chrome.size)
        mask.putdata([0 if rgb == (190, 35, 83) else 255 for rgb in (chrome.getpixel((x, y)) for y in range(200) for x in range(320))])
        assert Image.composite(diff, Image.new("RGB", diff.size), mask).getbbox() is None
        assert diff.getbbox() is None

    return steps, verify


if __name__ == "__main__":
    out = root.parents[1] / "target/css-progress"
    out.mkdir(parents=True, exist_ok=True)
    with chrome(sys.argv[sys.argv.index("--browser")+1]) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    check_diagnostics(Path(sys.argv[1]).resolve(), out)
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        run = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:1800])
        verify(mode)
