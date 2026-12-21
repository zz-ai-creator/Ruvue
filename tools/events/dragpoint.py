"""Replay DragPoint against native HTML and Vue listeners in Chromium."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_suffix(".json").read_text())
with sync_playwright() as pw:
    for scale in (1, 1.25, 2):
        browser = pw.chromium.launch(executable_path=args.browser,
                                     args=[f"--force-device-scale-factor={scale}"])
        for runtime in ("html", "vue"):
            page = browser.new_page(no_viewport=True)
            assert page.evaluate("devicePixelRatio") == scale
            page.set_content("""<style>body{margin:0}div{width:180px;height:60px}</style>
              <main><div draggable="true" @dragstart="record" @dragend="record">Source</div>
              <div @dragenter="record" @dragover.prevent @drop.prevent="record">Target</div></main>""")
            page.evaluate("""() => {
              window.log = [];
              window.record = e => log.push([e.type,e.clientX,e.clientY,e.button,e.buttons,e.detail]);
            }""")
            if runtime == "vue":
                page.add_script_tag(path=str(VUE))
                page.evaluate("() => {Vue.createApp({methods:{record:window.record}}).mount('main')}")
            else:
                page.evaluate("""() => {
                  const [src,dst] = document.querySelectorAll("div");
                  src.ondragstart = src.ondragend = dst.ondragenter = record;
                  dst.ondragover = e => e.preventDefault();
                  dst.ondrop = e => {e.preventDefault();record(e)};
                }""")
            for step in steps:
                op, arg = next(iter(step.items()))
                if op == "pointerDown":
                    page.mouse.move(*arg)
                    page.mouse.down()
                elif op == "pointerMove":
                    page.mouse.move(*arg)
                elif op == "pointerUp":
                    page.mouse.up()
                elif op == "assertVisible":
                    trace = page.evaluate("log")
                    result = "Log" + "".join(f" {x},{y}/{b}{bs}{d}" for _,x,y,b,bs,d in trace)
                    assert result == arg, (scale, runtime, trace)
                else:
                    raise AssertionError(op)
            assert [row[0] for row in trace] == ["dragstart", "dragenter", "drop", "dragend"]
            (OUT / f"dragpoint-{runtime}-{scale}.json").write_text(json.dumps(trace))
            print(runtime, scale, len(trace))
            page.close()
        browser.close()
