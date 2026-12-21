"""Replay physical keyboard and mouse edges against the native scenario assertions."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_suffix(".json").read_text())
events = ["pointerdown", "pointermove", "pointerup", "click", "auxclick"]
with sync_playwright() as pw:
    for scale in (1, 1.25, 2):
        browser = pw.chromium.launch(executable_path=args.browser,
                                     args=[f"--force-device-scale-factor={scale}"])
        for runtime in ("html", "vue"):
            page = browser.new_page(no_viewport=True)
            assert page.evaluate("devicePixelRatio") == scale
            bindings = " ".join(f'@{name}="seen"' for name in events)
            page.set_content(f'<main><div style="width:160px;height:80px" {bindings}></div></main>')
            page.evaluate("""() => {
              window.log = [];
              window.seen = e => log.push([e.type, [e.shiftKey,e.ctrlKey,e.altKey,e.metaKey].map(Number).join("")]);
            }""")
            if runtime == "vue":
                page.add_script_tag(path=str(VUE))
                page.evaluate("() => {Vue.createApp({methods:{seen:window.seen}}).mount('main')}")
            else:
                page.evaluate("names => names.forEach(n => document.querySelector('div').addEventListener(n, seen))", events)
            page.mouse.move(*steps[1]["pointerDown"])
            page.evaluate("log.length=0")
            for step in steps:
                op, arg = next(iter(step.items()))
                if op == "keyDown":
                    page.keyboard.down(arg)
                elif op == "keyUp":
                    page.keyboard.up(arg)
                elif op == "pointerDown":
                    page.mouse.down()
                elif op == "pointerMove":
                    page.mouse.move(*arg)
                elif op == "pointerUp":
                    page.mouse.up()
                elif op == "auxClick":
                    assert arg["button"] == 1
                    page.mouse.down(button="middle")
                    page.mouse.up(button="middle")
                elif op == "assertVisible":
                    trace = page.evaluate("log")
                    assert "Log " + " ".join(flags for _, flags in trace) == arg, trace
                elif op == "click":
                    break  # Named automation activation has no physical pointer equivalent.
                else:
                    raise AssertionError(op)
            assert [name for name, _ in trace] == events[:4] + [events[0], events[2], events[4]]
            (OUT / f"pointermods-{runtime}-{scale}.json").write_text(json.dumps(trace))
            print(runtime, scale, len(trace))
            page.close()
        browser.close()
