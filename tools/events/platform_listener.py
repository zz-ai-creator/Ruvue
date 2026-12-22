"""Replay the actual script listener bodies against DOM and Vue in Chrome."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

here = Path(__file__).parent
parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
fixture = (here / "PlatformListenerJS.rv").read_text(encoding="utf8")
script = fixture.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]
scenario = json.loads((here / "platformlistener.json").read_text(encoding="utf8"))
html = """<!doctype html><main id="app">
<div id="outer" @click="bubble"><button id="leaf" @click="target">Leaf</button></div>
<button @click="install">Install</button><input id="edit"><button @click="replay">Replay</button>
</main>"""
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for vue in (False, True):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content(html)
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""(vue)=>{
            const ref=vue ? Vue.ref : value=>({value})
        """ + script + """
            const handlers={target,bubble,install,replay}
            if(vue) Vue.createApp({methods:handlers}).mount("#app")
            else for(const el of document.querySelectorAll("*")){
                const name=el.getAttribute("@click")
                if(name)el.addEventListener("click",handlers[name])
            }
            window.readLog=()=>"Log"+log.value+"!"
        }""", vue)
        trace = []
        for step in scenario:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "focus":
                page.locator("#edit").focus()
            elif action == "type":
                page.keyboard.type(value)
            elif action == "assertVisible":
                trace.append(page.evaluate("readLog()"))
                assert trace[-1] == value, (trace, errors)
            elif action == "assertValue":
                assert page.locator("#edit").input_value() == value["value"]
            else:
                raise AssertionError(step)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"platformlistener-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, len(scenario), trace)
        page.close()
    browser.close()
