"""Check the original validator theme against projected ARIA states."""
from pathlib import Path
import hashlib
import json
import sys

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

root = Path(__file__).resolve().parent
hint = "--hint" in sys.argv
out = root.parents[1] / ("target/css-validator-hint" if hint else "target/css-validator")
out.mkdir(parents=True, exist_ok=True)
sheet = (root / "node_modules/daisyui/components/validator.css").read_bytes()
assert hashlib.sha256(sheet).hexdigest() == "843265dd6992cd3a2abd06319d7a28dd00509b06322c9edc79a06f99efa24e42"
(out / "validator.css").write_bytes(sheet)
markup = """<window width="320px" height="200px">
<input type="checkbox" aria-label="Toggle" v-model="state.invalid"/>
<div class="validator">
  <input aria-label="Field" class="field" :aria-invalid="state.invalid" v-model="state.text"/>
  <div class="indicator"></div>
</div></window>"""
if hint:
    markup = markup.replace("</window>", '<span class="validator-hint">Hint</span></window>')
css = """:root {--color-error:#be2353;}
body {margin:0;}
window,.validator {display:flex;flex-direction:column;align-items:flex-start;}
input {margin:0;width:100px;height:32px;box-sizing:border-box;}
.indicator {width:100px;height:32px;background:var(--input-color,#196ac4);}"""
(out / "App.rv").write_text(
    f'<template>{markup}</template><script lang="rust">#[derive(Default)] struct State {{invalid:bool,text:String}}</script>'
    f'<style src="validator.css"></style><style>{css}</style>', encoding="utf8")
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=sys.argv[sys.argv.index("--browser")+1])
    page = browser.new_page(viewport={"width":320,"height":200})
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
        steps.extend([{"advanceMs":1000},{"screenshot":str(out / f"{index}.png")}])
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required","off"):
    for index in range(3):
        (out / f"{index}.png").unlink(missing_ok=True)
    run = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:900])
    for index in range(3):
        (out / f"{mode}-{index}.png").write_bytes((out / f"{index}.png").read_bytes())
assert (out / "validator.css").read_bytes() == sheet
for index in range(3):
    chrome, shared, compiled = [Image.open(out / f"{mode}-{index}.png").convert("RGB")
                                for mode in ("chrome","required","off")]
    diff=ImageChops.difference(chrome,shared)
    print(index, chrome.getpixel((20,80)),shared.getpixel((20,80)),diff.getbbox())
    assert ImageChops.difference(shared,compiled).getbbox() is None
    expected = (190,35,83) if index == 1 else (25,106,196)
    assert chrome.crop((0,64,100,96)).getcolors() == [(3200,expected)]
    assert diff.crop((0,32,320,200)).getbbox() is None
    if "--strict" in sys.argv:
        assert diff.getbbox() is None
