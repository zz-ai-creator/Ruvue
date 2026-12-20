"""Check values on either side of a native edit, including a canceled edit."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_name("beforevalue.json").read_text())
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("<main><div><input></div></main>")
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime => {
            window.trace = "Log"
            function see(e) {
                trace += " "+e.eventPhase+(e.defaultPrevented?"!":"")+":"+e.target.value
            }
            if (runtime === "vue") {
                Vue.createApp({
                    data:()=>({title:""}), methods:{see},
                    template:'<div @beforeinput.capture="see" @beforeinput="see"><input v-model="title" @beforeinput.prevent.once="see" @beforeinput="see" @input="see"></div>'
                }).mount("main")
            } else {
                const field=document.querySelector("input")
                field.parentNode.addEventListener("beforeinput",see,true)
                field.parentNode.addEventListener("beforeinput",see)
                field.addEventListener("beforeinput",e=>{ e.preventDefault();see(e) },{once:true})
                field.addEventListener("beforeinput",see)
                field.addEventListener("input",see)
            }
        }""", runtime)
        field = page.locator("input")
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "focus":
                field.focus()
            elif action in ("type","key"):
                page.keyboard.press(value)
            elif action == "assertValue":
                assert field.input_value() == value["value"]
            elif action == "assertVisible":
                actual = page.evaluate("trace")
                print(browser.version, runtime, actual)
                (OUT / f"before-value-{runtime}.json").write_text(json.dumps(actual))
                assert actual == value
            else:
                raise ValueError(action)
        page.close()
    browser.close()
