"""Compare the same delegated listener across alternating native controls."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads(Path(__file__).with_name("adaptermixed.json").read_bytes())
fixture = Path(__file__).with_name("AdapterMixedJS.rv").read_text(encoding="utf8")
listener = fixture.split("function seen", 1)[1].split("</script>", 1)[0]
controls = fixture.split("<window ", 1)[1].split(">", 1)[1].split("<text>", 1)[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content("<main>" + controls + "<output>Log{{ log }}!</output></main>")
        if runtime == "vue":
            page.add_script_tag(path=str(VUE))
            assert page.evaluate("Vue.version") == "3.5.22"
        page.evaluate("""runtime=>{
            const output = document.querySelector("output")
            const log = runtime==="vue" ? Vue.ref("") : {
                get value(){return output.textContent.slice(3,-1)},
                set value(text){output.textContent="Log"+text+"!"}
            }
            function seen""" + listener + """
            if(runtime==="vue"){
                Vue.createApp({setup:()=>({seen,log,checked:Vue.ref(false),query:Vue.ref("")})}).mount("main")
            } else {
                log.value=""
                document.querySelector("main>div").addEventListener("input",seen)
            }
        }""", runtime)
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_label(value, exact=True).click()
            elif action == "focus":
                page.get_by_label(value, exact=True).focus()
            elif action == "type":
                page.keyboard.type(value)
            elif action == "key":
                page.keyboard.press(value)
            elif action == "assertFocused":
                assert page.get_by_label(value, exact=True).evaluate("el=>el===document.activeElement")
            elif action == "assertVisible":
                assert page.locator("output").is_visible()
                actual = page.locator("output").inner_text()
                assert actual == value, (runtime, actual, value)
            else:
                raise ValueError(step)
            trace.append([step, page.locator("output").inner_text()])
        report = {"browser": browser.version, "runtime": runtime, "steps": trace}
        (OUT / f"adapter-mixed-{runtime}.json").write_text(json.dumps(report, indent=2))
        print(browser.version, runtime, len(trace), trace[-1][1])
        page.close()
    browser.close()
