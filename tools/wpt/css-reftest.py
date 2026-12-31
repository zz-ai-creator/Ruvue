"""Local HTML match reftests. Kept separate from upstream WPT counts."""
from pathlib import Path
import argparse
import json
import sys

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tools/css-compat"))
from browser_case import chrome, page_for
from offline_batch import require, run

CASES = [
    ("base", 4, 3, 6, "#123456"),
    ("color", 4, 3, 6, "#a92374"),
    ("edges", 9, 7, 13, "#a92374"),
    ("reset", 0, 0, 0, "#123456"),
]
MARKUP = '<div class="box"><div class="first"></div><div class="second"></div></div>'


def check(cli, browser, out, name, pad, margin, gap, color):
    out.mkdir(parents=True, exist_ok=True)
    css = f"""
.box {{ display:flex; flex-direction:row; width:160px; height:96px;
        box-sizing:border-box; background-color:#ffffff; padding:{pad}px; gap:{gap}px }}
.first {{ width:20px; height:16px; margin-left:{margin}px; background-color:{color} }}
.second {{ width:12px; height:20px; background-color:#008040 }}
"""
    x = pad + margin
    reference = f"""<!doctype html><body style="margin:0">
<div style="position:absolute;left:{x}px;top:{pad}px;width:20px;height:16px;background:{color}"></div>
<div style="position:absolute;left:{x+20+gap}px;top:{pad}px;width:12px;height:20px;background:#008040"></div>"""
    test = f'<!doctype html><link rel="match" href="ref.html"><style>body{{margin:0}}{css}</style>{MARKUP}'
    for file, body in [("ref", reference), ("test", test)]:
        path = out / (file + ".html")
        path.write_text(body, encoding="utf8")
        with page_for(browser, 160, 96) as page:
            page.goto(path.as_uri())
            page.screenshot(path=out / (file + ".png"))
    source = out / "App.rv"
    source.write_text(f'<template><window width="160px" height="96px">{MARKUP}</window></template>'
                      f'<style>{css}</style>', encoding="utf8")
    target = out / "native.png"
    target.unlink(missing_ok=True)
    scenario = out / "steps.json"
    scenario.write_text(json.dumps([{"screenshot": str(target)}]), encoding="utf8")
    raw, _, _ = run([cli, "test", source, "--scenario", scenario, "--engine", "native", "--json"], timeout=900)
    result = json.loads(raw)
    require(result["ok"] and not result["diagnostics"], result)
    expected = Image.open(out / "ref.png").convert("RGB")
    require(expected.size == (160, 96) and len(expected.getcolors()) == 3, name)
    for frame in ["test", "native"]:
        actual = Image.open(out / (frame + ".png")).convert("RGB")
        require(actual.size == expected.size, actual.size)
        diff = ImageChops.difference(expected, actual).getbbox()
        require(diff is None, (name, frame, diff))
    print(name, "Chrome test/reference and Ruvue RGB exact")



def canvas_frames(cli, browser, out):
    out.mkdir(parents=True, exist_ok=True)
    commands = [
        'c.fillStyle="#123456"; c.fillRect(0,0,160,96)',
        'c.fillStyle="#ee3366"; c.fillRect(0,0,16,16); c.fillRect(160,96,-16,-16)',
        'c.save(); c.translate(64,48); c.scale(-2,-1); c.clearRect(4,5,16,13); c.restore()',
        'c.clearRect(0,0,160,96); c.fillStyle="#008040"; c.fillRect(10,12,7,9)',
    ]
    with page_for(browser, 160, 96) as page:
        page.set_content('<body style="margin:0;background:white"><canvas width="160" height="96"></canvas>')
        for i, cmd in enumerate(commands):
            page.evaluate("() => {const c=document.querySelector('canvas').getContext('2d');" + cmd + "}")
            page.screenshot(path=out / f"reference-{i}.png")
    engine = "native"
    source = out / "Draw.rv"
    source.write_text("""<script lang="rust">
#[derive(Default)]
struct State {step:i32}
impl State {
    fn draw(&mut self,tasks:&mut Tasks<Self>){
        let c=tasks.host().document().get_element_by_id("c").unwrap().get_context_2d().unwrap();
        match self.step {
            0 => assert!(c.set_fill_style([0x12,0x34,0x56]) && c.fill_rect(0.,0.,160.,96.)),
            1 => assert!(c.set_fill_style([0xee,0x33,0x66]) && c.fill_rect(0.,0.,16.,16.) && c.fill_rect(160.,96.,-16.,-16.)),
            2 => assert!(c.save() && c.translate(64.,48.) && c.scale(-2.,-1.) && c.clear_rect(4.,5.,16.,13.) && c.restore()),
            3 => assert!(c.clear_rect(0.,0.,160.,96.) && c.set_fill_style([0,128,64]) && c.fill_rect(10.,12.,7.,9.)),
            _ => unreachable!()
        }
        self.step+=1;
    }
}
</script>
<template><window width="160px" height="144px"><div class="panel"><canvas id="c" class="plot"/></div><button @click="draw()">Draw</button></window></template>
<style>.panel { width:160px; height:96px; background-color:#ffffff } .plot { width:160px; height:96px }</style>
""", encoding="utf8")
    steps = []
    for i in range(len(commands)):
        target = out / f"{engine}-{i}.png"
        target.unlink(missing_ok=True)
        steps.extend([{"click": "Draw"}, {"screenshot": str(target)}])
    scenario = out / f"{engine}.json"
    scenario.write_text(json.dumps(steps), encoding="utf8")
    raw, _, _ = run([cli, "test", source, "--scenario", scenario, "--engine", engine, "--json"], timeout=900)
    report = json.loads(raw)
    require(report["ok"] and report["engine"] == engine and not report["diagnostics"], report)
    for i in range(len(commands)):
        expected = Image.open(out / f"reference-{i}.png").convert("RGB")
        actual = Image.open(out / f"{engine}-{i}.png").convert("RGB")
        require(actual.size == (160, 144) and expected.size == (160, 96), actual.size)
        diff = ImageChops.difference(actual.crop((0, 0, 160, 96)), expected).getbbox()
        require(diff is None, (engine, i, diff))
    print(engine, "four Canvas frames match Chrome RGB")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with chrome(args.browser) as browser:
        for case in CASES:
            check(args.cli.resolve(), browser, ROOT / "target/wpt/css" / case[0], *case)
        canvas_frames(args.cli.resolve(), browser, ROOT / "target/wpt/canvas-scene")
