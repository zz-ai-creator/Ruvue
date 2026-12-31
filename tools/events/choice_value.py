"""Compare direct value and checked state with HTML and Vue using real clicks."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_name("choicevalue.json").read_text())
template = Path(__file__).with_name("ChoiceValue.browser.html").read_text().split("<template>")[1].split("</template>")[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("<main>" + template + "</main>")
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime => {
            window.trace="Log"
            function seen(e) {
                if(e.eventPhase===2 && !e.target.indeterminate)
                    trace += " "+e.type+":"+e.target.value+":"+e.target.checked
            }
            if(runtime==="vue") {
                Vue.createApp({data:()=>({checked:false,pick:"",log:""}),methods:{seen}}).mount("main")
            } else {
                for(const el of document.querySelectorAll("input"))
                    for(const name of ["click","input","change"]) el.addEventListener(name,seen)
            }
        }""", runtime)
        for step in steps:
            if "click" in step:
                page.get_by_label(step["click"], exact=True).click()
            else:
                actual = page.evaluate("trace")
                (OUT / f"choice-value-{runtime}.json").write_text(json.dumps(actual))
                assert actual == step["assertVisible"], actual
        print(browser.version, runtime, actual)
        page.close()
    browser.close()
