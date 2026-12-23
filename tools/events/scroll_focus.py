"""Verify focus movement, clipping and manual scrolling in Chromium."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
fixture = (here / "ScrollFocus.rv").read_text(encoding="utf8")
style = fixture.split("<style scoped>")[1].split("</style>")[0]
markup = fixture.split('<window width="320px" height="240px">')[1].split("</window>")[0]
markup = markup.replace('<div class="space"/>', '<div class="space"></div>')
steps = json.loads((here / "scrollfocus.json").read_bytes())

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width":320, "height":240})
    page.set_content("<style>body{margin:0}" + style + "</style>" + markup)
    trace = []
    for step in steps:
        op, arg = next(iter(step.items()))
        if op == "key":
            page.keyboard.press(arg)
        elif op == "wheel":
            page.mouse.move(*arg["at"])
            page.mouse.wheel(0, arg["deltaY"])
            page.wait_for_function('document.querySelector(".viewport").scrollTop===0')
        elif op == "assertFocused":
            assert page.evaluate("document.activeElement.textContent") == arg
        else:
            box = page.get_by_role("button", name=arg["label"], exact=True).bounding_box()
            if op == "assertBounds":
                assert box["y"] == arg["y"], (box, arg)
            elif op == "assertHidden":
                assert box["y"] >= 120 or box["y"] + box["height"] <= 0
            elif op != "inspect":
                raise AssertionError(step)
        trace.append(page.evaluate("""()=>({
            focus:document.activeElement.textContent,
            offset:document.querySelector(".viewport").scrollTop,
            y:document.querySelectorAll("button")[1].getBoundingClientRect().y
        })"""))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "scrollfocus-chrome.json").write_text(
        json.dumps({"browser":browser.version,"trace":trace}), encoding="utf8")
    print(browser.version,len(trace),[row["offset"] for step,row in zip(steps,trace) if "key" in step])
    browser.close()
