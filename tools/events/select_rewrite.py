"""Replay explicit select value replacement during input in Chrome and Vue."""
import argparse
import json
from pathlib import Path
from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
fixture = (here / "SelectRewriteJS.rv").read_text(encoding="utf8")
script = fixture.split('<script setup lang="js">')[1].split('</script>')[0]
template = fixture.split('<template>')[1].split('</template>')[0]
steps = json.loads((here / "selectrewrite.json").read_bytes())
OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for mode in ("html", "vue"):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<main id="app">' + template.replace("<window ", "<div ").replace("</window>", "</div>") + "</main>")
        if mode == "vue":
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
        """ + script + """
            if(vue) Vue.createApp({setup:()=>({choice,log,input,changed})}).mount("#app")
            else {
                const el=document.querySelector('select')
                el.addEventListener("input",()=>{input(el.value);el.value=choice.value})
                el.addEventListener("change",()=>changed(el.value))
            }
            window.readLog=()=>"Log"+log.value+"!"
        }""", mode == "vue")
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "focus":
                select = page.get_by_role("combobox", name=value, exact=True)
                select.focus()
            elif action == "key":
                page.keyboard.press(value)
                trace.append([select.input_value(), page.evaluate("readLog()")])
            else:
                assert action == "assertVisible" and trace[-1][1] == value, (mode, trace, step)
        assert [row[0] for row in trace] == ["c", "", "a"]
        assert not errors, errors
        (OUT / f"selectrewrite-{mode}.json").write_text(
            json.dumps({"browser":browser.version,"trace":trace}),encoding="utf8")
        print(browser.version, mode, len(steps), trace[-1])
        page.close()
    browser.close()
