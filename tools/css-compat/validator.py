"""Check the original validator theme against projected ARIA states."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from browser_case import chrome, page_for
from visual_policy import compare, regions
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent


def prepare(browser, out, options):
    hint = "--hint" in options
    sheet = (root / "node_modules/daisyui/components/validator.css").read_bytes()
    assert hashlib.sha256(sheet).hexdigest() == "843265dd6992cd3a2abd06319d7a28dd00509b06322c9edc79a06f99efa24e42"
    (out / "validator.css").write_bytes(sheet)
    markup = """<div class="comparison-root">
<input type="checkbox" aria-label="Toggle" v-model="state.invalid"/>
<div class="validator">
  <input aria-label="Field" class="field" :aria-invalid="state.invalid" v-model="state.text"/>
  <div class="indicator"></div>
</div></div>"""
    if hint:
        markup = markup.removesuffix("</div>") + '<span class="validator-hint">Hint</span></div>'
    css = """:root {--color-error:#be2353;}
body {margin:0;}
.comparison-root {font-family:Calibri;overflow-wrap:normal}
.comparison-root,.validator {display:flex;flex-direction:column;align-items:flex-start;}
input {margin:0;width:100px;height:32px;box-sizing:border-box;}
.indicator {width:100px;height:32px;background:var(--input-color,#196ac4);}"""
    (out / "App.rv").write_text(
        f'<template width="320px" height="200px">{markup}</template><script lang="rust">#[derive(Default)] struct State {{invalid:bool,text:String}}</script>'
        f'<style src="validator.css"></style><style>{css}</style>', encoding="utf8")
    steps = []
    zones = {}
    with page_for(browser, 320, 200) as page:
        page.set_content("<!doctype html><style>" + sheet.decode() + css + "</style>" + markup)
        page.evaluate("""() => {
        const check = document.querySelector("input")
        const sync = () => document.querySelector(".field").setAttribute("aria-invalid", String(check.checked))
        check.addEventListener("change",sync)
        sync()
    }""")
        for index in range(3):
            if index:
                page.get_by_label("Toggle").click()
                steps.append({"click":"Toggle"})
            if hint:
                color = page.locator(".validator-hint").evaluate("el => getComputedStyle(el).color")
                assert color == ("rgb(190, 35, 83)" if index == 1 else "rgb(0, 0, 0)"), color
                steps.append({"assertStyle": {"label":"Hint","color":"#be2353" if index == 1 else "#000000"}})
            page.screenshot(path=out / f"chrome-{index}.png", animations="disabled")
            zones[index] = regions(page)
            steps.extend([{"advanceMs":1000},{"screenshot":str(out / f"{index}.png")}])

    def verify(tag):
        for step in steps:
            if "screenshot" in step:
                path = Path(step["screenshot"])
                path.replace(out / (tag + "-" + path.name))
        assert (out / "validator.css").read_bytes() == sheet
        for index in range(3):
            chrome, shared = [Image.open(out / f"{mode}-{index}.png").convert("RGB")
                                        for mode in ("chrome", tag)]
            diff=ImageChops.difference(chrome,shared)
            print(index, chrome.getpixel((20,80)),shared.getpixel((20,80)),diff.getbbox())
            if tag == "off":
                other = Image.open(out / f"required-{index}.png").convert("RGB")
                assert ImageChops.difference(shared, other).getbbox() is None
            expected = (190,35,83) if index == 1 else (25,106,196)
            assert chrome.crop((0,64,100,96)).getcolors() == [(3200,expected)]
            assert shared.crop((0,64,100,96)).getcolors() == [(3200,expected)]
            compare(chrome, shared, zones[index], (0,32,320,200))
            if "--strict" in options:
                assert diff.getbbox() is None

    return steps, verify


if __name__ == "__main__":
    hint = "--hint" in sys.argv
    out = root.parents[1] / ("target/css-validator-hint" if hint else "target/css-validator")
    out.mkdir(parents=True, exist_ok=True)
    with chrome(sys.argv[sys.argv.index("--browser")+1]) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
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
