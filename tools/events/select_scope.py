"""Check that only a select owner's render patches its controlled value."""
import argparse
import json
from pathlib import Path
from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
OUT.mkdir(parents=True, exist_ok=True)


def fixture(name):
    source = (here / (name + "JS.rv")).read_text(encoding="utf8")
    script = source.split('<script setup lang="js">')[1].split('</script>')[0]
    script = "\n".join(line for line in script.splitlines() if not line.startswith("import "))
    template = source.split("<template>")[1].split("</template>")[0]
    return script, template.replace("<window ", "<div ").replace("</window>", "</div>")


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for name in ("SelectSilent", "BoundSelect", "BoundRendered", "SelectRebind", "SelectBubble",
                 "SelectScope", "SelectRoot", "SelectOrigin"):
        script, template = fixture(name)
        child_name = {"SelectRoot": "SelectAnchor", "SelectRebind": "SelectRebindLeaf"}.get(name, "SelectLeaf")
        child, child_template = fixture(child_name)
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<main id="app"></main>')
        page.add_script_tag(path=str(VUE))
        page.evaluate("""([template,leaf,childName])=>{
            const {ref}=Vue
            const SelectLeaf={template:leaf,setup(){
        """ + child + """
                return {selected,...(typeof record==="undefined"?{}:{required,committed,record})}
            }}
            Vue.createApp({template,components:{[childName]:SelectLeaf},setup(){
        """ + script + """
                return {log,input,changed,...(typeof show==="undefined"?{}:{show}),...(typeof middle!=='undefined'?{middle,first,last,missing}:
                    typeof selected!=='undefined'?{selected,blank,required}:{})}
            }}).mount("#app")
        }""", [template, child_template, child_name])
        if name in ("SelectBubble", "SelectRebind"):
            page.evaluate("""()=>{
                const ids = new WeakMap()
                let next = 0
                window.trace = []
                const record = e => {
                    if (!ids.has(e)) ids.set(e, ++next)
                    trace.push([ids.get(e), e.eventPhase, e.target.value, e.isTrusted])
                }
                document.addEventListener("change", record, true)
                document.querySelector("select").addEventListener("change", record, true)
                document.addEventListener("change", record)
            }""")
        steps = json.loads((here / (name.lower() + ".json")).read_bytes())
        results = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "focus":
                select = page.get_by_role("combobox", name=value, exact=True)
                select.focus()
            elif action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "key":
                page.keyboard.press(value)
            elif action == "assertVisible":
                if value.startswith(("Log","Commit")):
                    actual = page.locator("text").filter(has_text="Log" if value.startswith("Log") else "Commit").text_content()
                else:
                    actual = page.locator("select").evaluate_all(
                        "els=>els.map(e=>e.selectedOptions[0]?.textContent)")
                    assert value in actual, (name, step, actual)
                    continue
                assert actual == value, (name, step, actual)
                results.append(actual)
            else:
                raise AssertionError(step)
        assert not errors, errors
        trace = page.evaluate("window.trace || []")
        if name in ("SelectBubble", "SelectRebind"):
            final = ["a", "a"] if name == "SelectBubble" else ["c", ""]
            assert trace == [
                [i, phase, value, True]
                for i, bound in enumerate(final, 1)
                for phase, value in ((1, "b"), (2, "b"), (3, bound))
            ], (name, trace)
        (OUT / f"{name.lower()}-vue.json").write_text(
            json.dumps({"browser":browser.version,"logs":results,"change":trace}), encoding="utf8")
        print(name, browser.version, len(steps), results[-1])
        page.close()
    browser.close()
