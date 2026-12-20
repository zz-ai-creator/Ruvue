"""Compare layout-boxes 1 with Chrome and isolate missing inline-size containment."""
import argparse
import json
from pathlib import Path
import subprocess
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("ruvis", type=Path, help="Path to the candidate ruvis crate")
parser.add_argument("--browser", required=True)
args = parser.parse_args()
source = Path(__file__).resolve()
out = source.parents[2] / "target/css-container-boxes"
out.mkdir(exist_ok=True, parents=True)
crate = args.ruvis.resolve(strict=True)
manifest = """[workspace]
[package]
name = "css-container-boxes"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "boxes"
path = %s
[dependencies]
ruvis = { path = %s, features = ["ui"] }
""" % (json.dumps(source.with_suffix(".rs").as_posix()), json.dumps(crate.as_posix()))
(out / "Cargo.toml").write_text(manifest, encoding="utf8")
result = subprocess.run(["cargo", "run", "--quiet", "--bin", "boxes"], cwd=out,
                        stdout=subprocess.PIPE, text=True, check=True)
native = {label: [float(w), float(h)] for label, w, h in
          (line.split() for line in result.stdout.splitlines())}
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": 400, "height": 200}, device_scale_factor=1.25)
    page.set_content("""<!doctype html><style>
    section {display:flex;position:absolute;left:0;top:0;box-sizing:border-box;
             width:320px;height:60px;padding:4px 8px;border:2px solid}
    section div {flex:none;width:180px;height:16px}
    #offscreen {left:800px}
    #fractional {width:319.75px}
    #percentage {width:75%}
    #intrinsic {width:max-content}
    </style>""" + "".join(f'<section id="{key}"><div></div></section>'
                          for key in ("fixed", "offscreen", "intrinsic", "percentage", "fractional")))
    measure = """() => new Promise(resolve => {
      const boxes = {};
      const observer = new ResizeObserver(entries => {
        for (const {target, contentRect} of entries)
          boxes[target.id] = [contentRect.width, contentRect.height];
        if (Object.keys(boxes).length === document.querySelectorAll("section").length) { observer.disconnect(); resolve(boxes); }
      });
      document.querySelectorAll("section").forEach(el => observer.observe(el));
    })"""
    ordinary = page.evaluate(measure)
    page.add_style_tag(content="section {container-type:inline-size}")
    contained = page.evaluate(measure)
    browser.close()
report = dict(native=native, chrome=ordinary, chrome_inline_size=contained)
(out / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")
print(report)
assert native == ordinary
assert ordinary["fixed"] == ordinary["offscreen"] == [300, 48]
assert contained["fixed"] == contained["offscreen"] == [300, 48]
assert ordinary["fractional"] == contained["fractional"] == [299.75, 48]
assert ordinary["percentage"] == contained["percentage"] == [280, 48]
assert ordinary["intrinsic"] == [180, 48] and contained["intrinsic"] == [0, 48]
