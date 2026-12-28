"""Replay capture, child cancellation and bubbling using trusted clicks."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_name("adapterbridge.json").read_bytes())
fixture = Path(__file__).with_name("AdapterBridgeJS.rv").read_text(encoding="utf8")
handlers = fixture.split("let previous", 1)[1].split("</script>", 1)[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("""
          <main>
            <div id="parent" @click.capture="capture" @click="bubble">
              <native-button></native-button>
            </div>
            <button id="verify" @click="verify">Verify</button>
            <output id="script">Script{{ log }}!</output>
          </main>
        """)
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime=>{
            const template='<div><button id="native" @click="receive">Native</button><output id="rust">Rust{{ child }}!</output></div>'
            const bind=(id,label)=>runtime==="vue" ? Vue.ref("") : {
                get value(){return document.getElementById(id).textContent.slice(label.length,-1)},
                set value(text){document.getElementById(id).textContent=label+text+"!"}
            }
            const log=bind("script","Script"),child=bind("rust","Rust")
            let previous""" + handlers + """
            function receive(event){
                if(event.eventPhase!==2)throw Error("Expected target phase")
                if(event.defaultPrevented){child.value+="C";event.stopPropagation()}
                else {child.value+="T";event.preventDefault()}
            }
            if(runtime==="vue"){
                const app=Vue.createApp({setup:()=>({capture,bubble,verify,log})})
                app.component("native-button",{template,setup:()=>({receive,child})})
                app.mount("main")
            } else {
                document.querySelector("native-button").outerHTML=template
                log.value=child.value=""
                document.querySelector("#parent").addEventListener("click",capture,true)
                document.querySelector("#parent").addEventListener("click",bubble)
                document.querySelector("#native").addEventListener("click",receive)
                document.querySelector("#verify").addEventListener("click",verify)
            }
        }""", runtime)
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "assertVisible":
                assert page.get_by_text(value, exact=True).is_visible(), (runtime, value, trace)
            else:
                raise ValueError(step)
            trace.append([step, page.locator("output").all_inner_texts()])
        report = {"browser": browser.version, "runtime": runtime, "steps": trace}
        (OUT / f"adapter-bridge-{runtime}.json").write_text(json.dumps(report, indent=2))
        print(browser.version, runtime, len(trace), trace[-1][1])
        page.close()
    browser.close()
