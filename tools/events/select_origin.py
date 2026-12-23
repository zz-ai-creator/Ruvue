"""Compare navigation from a disabled or unmatched value with Chrome and Vue."""
import argparse
import json
from pathlib import Path
from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
fixture = (here / "SelectRenderedJS.rv").read_text(encoding="utf8")
script = fixture.split('<script setup lang="js">')[1].split('</script>')[0]
template = fixture.split('<template>')[1].split('</template>')[0]
steps = json.loads((here / "selectorigin.json").read_bytes())
OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    differences = []
    for mode in ("html","vue-observed","vue-rendered"):
        vue = mode != "html"
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        markup = template
        if mode == "vue-observed":
            markup = markup.replace("<text>Log{{ log }}!</text>","")
        page.set_content('<main id="app">' + markup.replace("<window ", "<div ").replace("</window>", "</div>") + "</main>")
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
        """ + script + """
            const fields={middle,first,last,missing}
            if(vue)Vue.createApp({setup:()=>({...fields,log,input,changed})}).mount("#app")
            else for(const el of document.querySelectorAll("select")){
                el.value=fields[el.getAttribute(":value")].value
                el.addEventListener("input",()=>input(el.value))
                el.addEventListener("change",()=>changed(el.value))
            }
            window.readLog=()=>"Log"+log.value+"!"
        }""", vue)
        trace = []
        origins = {"Middle":3, "First":0, "Last":7, "Missing":-1}
        expected_log = "Log!"
        previous = "Log!"
        scenario = json.loads((here / "selectrendered.json").read_bytes()) if mode == "vue-rendered" else steps
        assert len(scenario) == len(steps)
        for step, original in zip(scenario, steps, strict=True):
            if "assertVisible" not in original:
                assert step == original
            else:
                def inputs(entry):
                    return [token for token in entry["assertVisible"].rstrip("!").split() if token.startswith("I")]
                assert inputs(step) == inputs(original)
            action,value = next(iter(step.items()))
            if action == "focus":
                select = page.get_by_role("combobox",name=value,exact=True)
                select.focus()
                origin = select.evaluate("el=>el.selectedIndex")
                assert origin == origins[value], (value,origin)
            elif action == "key":
                page.keyboard.press(value)
                trace.append([origin,value,page.evaluate("readLog()")])
            else:
                assert action == "assertVisible"
                actual = trace[-1][-1]
                assert actual.startswith(previous[:-1]) and value.startswith(expected_log[:-1])
                observed = actual[len(previous)-1:-1]
                expected = value[len(expected_log)-1:-1]
                if observed != expected:
                    differences.append((mode,origin,trace[-1][1],observed,expected))
                previous, expected_log = actual, value
                # Restore the unchanged source after both events, before refocusing.
                select.evaluate("(el,i)=>el.selectedIndex=i",origin)
        assert not errors, errors
        (OUT / f"selectorigin-{mode}.json").write_text(
            json.dumps({"browser":browser.version,"trace":trace}),encoding="utf8")
        print(browser.version, mode, len(steps), trace[-1])
        page.close()
    browser.close()
    assert not differences, differences
