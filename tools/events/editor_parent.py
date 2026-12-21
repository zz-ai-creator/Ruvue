"""Compare delegated input/change on text, checkbox and select in HTML and Vue."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
scenario = json.loads(Path(__file__).with_name("editorparent.json").read_text())
expected = [s["assertVisible"] for s in scenario if s.get("assertVisible", "").startswith("Log")]

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("<main></main>")
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime => {
            window.trace = 'Log'
            const template = `<div @input.capture="record" @input="record" @change="commit">
              <div><input id="title" v-model="title"></div>
              <input type="checkbox" id="opt" value="opt" v-model="checked">
              <select v-model="choice"><option value="">Alpha</option><option value="b">Beta</option></select>
            </div>
            <div @change="commit"><textarea v-model="title"></textarea></div>
            <button>Next</button>`
            const state = {title:"", checked:false, choice:""}
            function record(e) {
                trace += " "+e.eventPhase+e.target.value+"/"+this.title+"/"+(e.inputType??"")
            }
            function commit(e) {trace += " C"+e.target.value}
            if (runtime==="vue") {
                Vue.createApp({data:()=>state,methods:{record,commit},template}).mount("main")
            } else {
                const main = document.querySelector("main")
                main.innerHTML=template
                const panel=main.firstElementChild
                panel.addEventListener("input",record.bind(state),true)
                panel.addEventListener("input",record.bind(state))
                main.addEventListener("change",commit)
                const text=main.querySelector("textarea")
                main.querySelector("#title").oninput=e=>text.value=state.title=e.target.value
                text.oninput=e=>state.title=e.target.value
            }
        }""", runtime)
        seen = []
        page.locator("#title").press("a")
        seen.append(page.evaluate("trace"))
        page.locator("button").focus()
        seen.append(page.evaluate("trace"))
        page.locator("textarea").press("End")
        page.keyboard.press("b")
        page.locator("button").focus()
        seen.append(page.evaluate("trace"))
        page.locator("#opt").click()
        seen.append(page.evaluate("trace"))
        page.locator("select").press("ArrowDown")
        seen.append(page.evaluate("trace"))
        print(browser.version, runtime, seen)
        (OUT / f"editor-parent-{runtime}.json").write_text(json.dumps(seen))
        assert seen == expected
        page.close()
    browser.close()
