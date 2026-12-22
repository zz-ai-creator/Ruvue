"""Compare nested modal focus requests to native dialog.showModal()."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
fixture = Path(__file__).with_name("ModalFocusJS.rv").read_text(encoding="utf8")
probe = fixture.split('from "ruvue/host"', 1)[1].split("const opened", 1)[0]
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("""<!doctype html>
        <button id="opener">Open</button>
        <dialog id="outer"><button id="more">More</button>
        <button>Done</button><dialog id="inner"><button id="inside">Inside</button>
        </dialog></dialog>""")
    page.evaluate("""()=>{
        const log={value:""}
    """ + probe + """
        document.querySelector("#opener").onclick=()=>document.querySelector("#outer").showModal()
        document.querySelector("#more").onclick=()=>document.querySelector("#inner").showModal()
        document.querySelector("#inside").onclick=probe
        window.readLog=()=>log.value
    }""")
    trace = []
    for key in ["Tab", "Enter", "Enter", "Enter", "Escape", "Escape"]:
        page.keyboard.press(key)
        trace.append(page.evaluate("()=>document.activeElement.id"))
    result = dict(browser=browser.version, focus=trace, log=page.evaluate("readLog()"))
    (OUT / "modal-focus.json").write_text(json.dumps(result), encoding="utf8")
    print(result)
    assert result["log"] == "II"
    assert trace == ["opener", "more", "inside", "inside", "more", "opener"]
    browser.close()
