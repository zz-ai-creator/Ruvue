"""Replay the same nested dispatch and listener lifecycle in Chromium and Vue."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
source = (here / "DispatchJS.rv").read_text(encoding="utf8")
script = source.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]
scenario = json.loads((here / "dispatch.json").read_text(encoding="utf8"))
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for vue in (False, True):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<!doctype html><main id="app"><div id="outer"><button id="leaf" @click="run">Dispatch</button></div></main>')
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
        """ + script + """
            if(vue) Vue.createApp({methods:{run}}).mount("#app")
            else document.getElementById("leaf").addEventListener("click",run)
            window.readLog=()=>result.value
        }""", vue)
        trace = []
        for step in scenario:
            if "click" in step:
                page.get_by_role("button", name=step["click"]).click()
            else:
                trace.append(page.evaluate("readLog()"))
                assert trace[-1] == step["assertVisible"], (trace, errors)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"dispatch-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, trace)
        page.close()
    browser.close()
