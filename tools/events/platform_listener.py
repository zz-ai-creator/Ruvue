"""Replay the actual script listener bodies against DOM and Vue in Chrome."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

here = Path(__file__).parent
parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
group = parser.add_mutually_exclusive_group()
parser.set_defaults(case="PlatformListener")
for flag, name in (
    ("--global-phase", "GlobalPhase"),
    ("--passive-defaults", "PassiveDefaults"),
    ("--event-bus", "EventBus"),
    ("--listener-errors", "ListenerErrors"),
):
    group.add_argument(flag, dest="case", action="store_const", const=name)
args = parser.parse_args()
case = args.case
fixture = (here / (case+"JS.rv")).read_text(encoding="utf8")
script = fixture.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]
scenario = json.loads((here / (case.lower()+".json")).read_text(encoding="utf8"))
html = """<!doctype html><main id="app">
<div id="outer" @click="bubble"><button id="leaf" @click="target">Leaf</button></div>
<button @click="install">Install</button><input id="edit"><button @click="replay">Replay</button>
</main>"""
handlers = "{target,bubble,install,replay}"
if case in ("ListenerErrors", "EventBus", "PassiveDefaults"):
    html = html.replace(' @click="bubble"', '').replace(' @click="target"', '')
    handlers = "{install,replay}"
if case == "ListenerErrors":
    script = """
        let reported=null
        window.addEventListener("error", e=>{
            if(e.error?.message==="expected listener error"){
                reported="callbackException"
                e.preventDefault()
            }
        })
        function takeWebError(){const error=reported;reported=null;return error}
    """ + script
if case == "EventBus":
    html = html.replace("</main>", '<button @click="phases">Phases</button><button @click="stopPhase">Stop phase</button></main>')
    handlers = "{install,replay,phases,stopPhase}"
if case == "PassiveDefaults":
    html = html.replace('<div id="outer"', '<div class="panel"><div class="content"></div></div><div id="outer"')
    html += "<style>" + fixture.split("<style>")[1]
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    differences = []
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
            const handlers=""" + handlers + """
            if(vue) Vue.createApp({methods:handlers}).mount("#app")
            else for(const el of document.querySelectorAll("*")){
                const name=el.getAttribute("@click")
                if(name)el.addEventListener("click",handlers[name])
            }
            const panel=document.querySelector(".panel")
            if(panel){
                panel.addEventListener("wheel", witness, {passive:false})
                panel.addEventListener("scroll", ()=>scrolled(panel.scrollTop))
            }
            window.readLog=()=>"Log"+log.value+"!"
        }""", vue)
        trace = []
        for step in scenario:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "wheel":
                page.mouse.move(*value["at"])
                page.mouse.wheel(0,value["deltaY"])
            elif action == "focus":
                page.locator("#edit").focus()
            elif action == "type":
                page.keyboard.type(value)
            elif action == "assertVisible":
                if case == "PassiveDefaults" and "DS" in value:
                    page.wait_for_function("expected=>readLog()===expected", arg=value, timeout=3000)
                    page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r())))")
                    assert page.locator(".panel").evaluate("el=>el.scrollTop") == 28
                trace.append(page.evaluate("readLog()"))
                if trace[-1] != value:
                    differences.append(("vue" if vue else "html", len(trace), trace[-1], value))
            elif action == "assertValue":
                assert page.locator("#edit").input_value() == value["value"]
            else:
                raise AssertionError(step)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"{case.lower()}-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, len(scenario), trace)
        page.close()
    browser.close()
    assert not differences, differences
