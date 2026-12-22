"""Capture the native range input oracle independently of any component."""
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

OUT = Path(__file__).resolve().parents[2] / "target/event-matrix/range-browser.json"
CASES = [
    {}, {"min": "1", "max": "10"}, {"min": "8", "max": "2"},
    {"max": "10", "step": "3", "value": "10"},
    {"min": "0", "max": "10", "step": "0.5", "value": "3.5"},
    {"min": "-1", "step": "0.1", "value": "-0.35"},
    {"step": "any", "value": "1.234"}, {"value": "0.5", "step": "2"},
    {"min": "1", "max": "3", "value": "bad", "step": "0"},
]
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome")
    page = browser.new_page()
    page.set_content("""<!doctype html><input type=range>
    <script>
    const el=document.querySelector("input"), log=[];
    for(const name of ["input","change"])
        document.addEventListener(name,e=>log.push([name,e.constructor.name,
            e.target.value,e.bubbles,e.cancelable,e.composed]));
    </script>""")
    rows = []
    for attrs in CASES:
        initial = page.evaluate("""attrs=>{
            for(const name of ['min','max','step','value'])el.removeAttribute(name);
            for(const [name,value] of Object.entries(attrs))el.setAttribute(name,value);
            el.value=attrs.value??'';
            el.focus(); log.length=0;
            return el.value;
        }""", attrs)
        keys = {}
        for key in ("ArrowRight", "PageUp", "End", "ArrowRight", "Home", "ArrowDown"):
            page.keyboard.press(key)
            keys.setdefault(key, []).append(page.evaluate("[el.value,log.splice(0)]"))
        rows.append(dict(attrs=attrs, initial=initial, keys=keys))
        print(attrs, initial, keys["ArrowRight"][0][0], keys["PageUp"][0][0], keys["End"][0][0])
    page.evaluate("""()=>{ el.min=0;el.max=10;el.step=0.5;el.value=3.5;
        el.style='margin:0;width:216px;height:24px'; log.length=0 }""")
    page.mouse.move(24,20)
    page.mouse.down()
    page.mouse.move(116,20,steps=3)
    page.mouse.move(216,20)
    drag = page.evaluate("log.splice(0)")
    page.mouse.up()
    release = page.evaluate("log.splice(0)")
    print(drag,release)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(dict(version=browser.version,rows=rows,drag=drag,release=release),
                              indent=2),encoding="utf8")
    browser.close()
