"""Replay the JS choice listeners and matrix assertions in offline Chromium."""
import argparse
import json
from pathlib import Path
import re

from boundary import OUT, VUE, sync_playwright


def fixture(case):
    here = Path(__file__).parent
    source = (here / f"{case}JS.rv").read_text(encoding="utf8")
    steps = json.loads((here / f"{case.lower()}.json").read_bytes())
    script = source.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]
    template = source.split("<template>", 1)[1].split("</template>", 1)[0]
    template = re.sub(r"<window[^>]*>", '<main id="app">', template)
    template = template.replace("</window>", "</main>")
    template = re.sub(r"<(/?)text\b", r"<\1span", template)
    return template, script, steps


def replay(browser, vue_path, case):
    template, script, steps = fixture(case)
    page = browser.new_page(offline=True)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    try:
        page.set_content("<!doctype html>" + template)
        if vue_path:
            page.add_script_tag(path=str(vue_path))
        version = page.evaluate("""([vue,radio])=>{
            const ref=vue ? Vue.ref : value=>({value})
        """ + script + """
            if(vue){
                const state=radio ? {picked,trace,observe,cancel,input,changed,run}
                                  : {checked,trace,clicked,input,change,run,other}
                Vue.createApp({setup:()=>state}).mount("#app")
                return Vue.version
            }
            const listen=(node,type,fn,opts)=>node.addEventListener(type,fn,opts)
            listen(document.querySelector('button'),'click',run)
            const spans=document.querySelectorAll("span")
            if(radio){
                const first=document.getElementById("first")
                const second=document.getElementById("second")
                first.checked=true
                for(const el of [first,second])
                    listen(el,"change",()=>{picked.value=el.value})
                listen(second,"click",observe)
                listen(second,"click",e=>{e.preventDefault();cancel()},{once:true})
                listen(second,"input",input)
                listen(second,"change",changed)
            }else{
                listen(document.querySelectorAll("button")[1],"click",other)
                const el=document.getElementById("box")
                listen(el,"change",()=>{checked.value=el.checked})
                listen(el,"click",clicked)
                listen(el,"keyup",e=>{if(e.key==="a") e.currentTarget.click()})
                listen(el,"input",input)
                listen(el,"change",change)
            }
            window.paint=()=>{
                spans[0].textContent="Trace"+trace.value+"!"
                if(radio)spans[1].textContent="Model"+picked.value+"!"
                else spans[1].hidden=!checked.value
            }
            return null
        }""", [bool(vue_path), case == "DispatchRadio"])
        records = []
        for step in steps:
            op, value = next(iter(step.items()))
            if op == "click":
                role = {"Other": "button", "Run": "button", "Pick A": "radio", "Box": "checkbox"}[value]
                page.get_by_role(role, name=value, exact=True).click(timeout=3000)
            if not vue_path:
                page.evaluate("paint()")
            visible = page.locator("main span:visible").all_text_contents()
            records.append([step, visible])
            assert not errors, (case, version, errors)
            if op == "assertVisible":
                assert value in visible, (case, version, records)
            elif op == "assertHidden":
                assert value not in visible, (case, version, records)
            else:
                assert op == "click", step
        return {"vue": version, "steps": records}
    finally:
        page.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--vue", type=Path, default=VUE)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        try:
            results = {"browser": browser.version}
            for case in ("DispatchChoice", "DispatchRadio"):
                plain, vue = [replay(browser, v, case) for v in (None, args.vue)]
                assert plain["steps"] == vue["steps"], (plain, vue)
                results[case] = {"html": plain, "vue": vue}
                print(case, browser.version, vue["vue"], len(vue["steps"]), flush=True)
            (OUT / "choice-listeners.json").write_text(json.dumps(results, indent=2), encoding="utf8")
        finally:
            browser.close()


if __name__ == "__main__":
    main()
