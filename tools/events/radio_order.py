"""Exercise radio traversal through repeated siblings in document order."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for direction in ("ltr", "rtl"):
        suffix = "" if direction == "ltr" else "rtl"
        steps = json.loads(Path(__file__).with_name(f"radioorder{suffix}.json").read_bytes())
        log = steps[-1]["assertVisible"]
        assert log.startswith("Log") and log.endswith("!") and len(log[3:-1]) % 2 == 0
        values = [log[i:i+2] for i in range(3, len(log) - 1, 2)]
        delegated = "Observed" + "".join(f"I{v}C{v}" for v in values) + "!"
        page = browser.new_page()
        page.set_content(f'<div role="radiogroup" dir="{direction}"></div><output>Log!</output><output id="events">Observed!</output>')
        page.evaluate("""()=>{
            const group=document.querySelector("div")
            for(const n of [1,2,3]){
                const row=group.appendChild(document.createElement("div"))
                for(const side of ["a","b"]){
                    const input=row.appendChild(document.createElement("input"))
                    input.type="radio"
                    input.name="pick"
                    input.value=n+side
                    input.checked=input.value==="2a"
                }
            }
            let events=""
            for(const type of ["input","change"]){
                document.body.addEventListener(type,e=>{
                    if(e.eventPhase!==3 || e.target.type!=="radio" || !e.target.checked)throw Error("Invalid radio event")
                    events+=(type==="input"?"I":"C")+e.target.value
                    document.querySelector("#events").textContent="Observed"+events+"!"
                })
            }
            let log=""
            group.onchange=e=>document.querySelector("output").textContent="Log"+(log+=e.target.value)+"!"
        }""")
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "key":
                page.keyboard.press(value)
            elif action == "assertFocused":
                actual = page.evaluate("[document.activeElement.value,document.activeElement.checked]")
                assert actual == [value, True], (direction, step, actual)
                trace.append(value)
            elif action == "assertVisible":
                assert page.locator("output").first.inner_text() == value
            else:
                raise ValueError(step)
        assert page.locator("#events").inner_text() == delegated
        (OUT / f"radio-order-{direction}.json").write_text(json.dumps([browser.version,trace]))
        print(browser.version, direction, trace)
        page.close()
    browser.close()
