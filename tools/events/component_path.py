"""Check platform propagation through a real Vue component and equivalent HTML."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

here = Path(__file__).parent
parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()


def body(name):
    source = (here / (name + "JS.rv")).read_text(encoding="utf8")
    return source.split('from "ruvue/host"', 1)[1].split("</script>", 1)[0]


scenario = json.loads((here / "componentpath.json").read_text(encoding="utf8"))
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for vue in (False, True):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<main id="app"></main>')
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
            const parentSetup=()=>{""" + body("ComponentPath") + """
                window.parentLog=log
                return {parent,nested}
            }
            const childSetup=()=>{""" + body("PathLeaf") + """
                window.childLog=log
                return {install,inspect}
            }
            const template='<div><button @click="install">Install</button><button id="leaf" @click="inspect">Leaf</button></div>'
            if(vue) Vue.createApp({
                template:'<div id="outer" @click="parent"><Inside/></div><button @click="nested">Nested</button>',
                setup:parentSetup,components:{Inside:{template,setup:childSetup}}
            }).mount("#app")
            else {
                document.querySelector("#app").innerHTML='<div id="outer" @click="parent">'+template+'</div><button @click="nested">Nested</button>'
                const handlers={...parentSetup(),...childSetup()}
                for(const el of document.querySelectorAll("*")){
                    const name=el.getAttribute("@click")
                    if(name)el.addEventListener("click",handlers[name])
                }
            }
        }""", vue)
        trace = []
        for step in scenario:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "assertVisible":
                name = "Parent" if value.startswith("Parent") else "Child"
                actual = page.evaluate("key=>window[key].value", name.lower() + "Log")
                trace.append(name + actual + "!")
                assert trace[-1] == value, (trace, errors)
            else:
                raise AssertionError(step)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"componentpath-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, len(scenario), trace)
        page.close()
    # The child installs the model before the authored change listener.
    # Drive the same element through a parent .click() and direct input.
    choices = json.loads((here / "childchoice.json").read_text(encoding="utf8"))
    for vue in (False, True):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<main id="app"></main>')
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
            const parent=()=>{""" + body("ChildChoice") + """
                return {toggle}
            }
            const child=()=>{""" + body("ChoiceLeaf") + """
                window.childLog=log
                window.picked=picked
                return {input,changed,picked}
            }
            const trigger='<button @click="toggle">Toggle</button>'
            const box='<input id="child-box" aria-label="Pick" type="checkbox" v-model="picked" @input="input" @change="changed">'
            if(vue) Vue.createApp({
                template:trigger+'<Child/>',setup:parent,
                components:{Child:{template:box,setup:child}}
            }).mount("#app")
            else {
                document.querySelector("#app").innerHTML=trigger+box
                const el=document.querySelector("input")
                const handlers=child()
                document.querySelector("button").addEventListener("click",parent().toggle)
                el.addEventListener("input",handlers.input)
                el.addEventListener("change",()=>handlers.picked.value=el.checked)
                el.addEventListener("change",handlers.changed)
            }
        }""", vue)
        trace = []
        for step in choices:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button" if value == "Toggle" else "checkbox", name=value).click()
                trace.append(page.evaluate("()=>[childLog.value,picked.value,document.querySelector('input').checked]"))
            elif value == "Selected":
                assert trace[-1][1:] == [action == "assertVisible"] * 2, (trace, errors)
            else:
                assert action == "assertVisible" and "Trace" + trace[-1][0] + "!" == value, (trace, errors)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"childchoice-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, len(choices), trace)
        page.close()
    remount = json.loads((here / "remountpath.json").read_text(encoding="utf8"))
    for vue in (False, True):
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.set_content('<main id="app"></main>')
        if vue:
            page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const ref=vue ? Vue.ref : value=>({value})
            const parent=()=>{""" + body("RemountPath") + """
                window.parentLog=log
                return {flip,probe,run,shown}
            }
            const child=()=>{""" + body("MountLeaf") + """
                window.childLog=trace
                // DOM registrations made directly on document are owned
                // by this scope in the host. Release them explicitly here.
                const cleanup=()=>{
                    document.removeEventListener("click",capture,true)
                    bus.removeEventListener("check",cancel)
                }
                if(vue)Vue.onUnmounted(cleanup)
                return {install,pressed,cleanup}
            }
            const controls='<button @click="flip">Flip</button><button @click="run">Run</button><button id="probe" @click="probe">Probe</button>'
            const template='<div><button @click="install">Install</button><button id="leaf" @click="pressed">Leaf</button></div>'
            if(vue)Vue.createApp({
                template:controls+'<div v-if="shown"><Child/></div>',setup:parent,
                components:{Child:{template,setup:child}}
            }).mount("#app")
            else {
                const app=document.querySelector("#app")
                app.innerHTML=controls+'<section></section>'
                const slot=app.querySelector("section")
                const handlers=parent()
                let current
                function render(){
                    current?.cleanup()
                    slot.innerHTML=handlers.shown.value?template:""
                    if(!handlers.shown.value)return
                    current=child()
                    for(const btn of slot.querySelectorAll("button"))
                        btn.addEventListener("click",current[btn.getAttribute("@click")])
                }
                for(const btn of app.querySelectorAll("button")){
                    const name=btn.getAttribute("@click")
                    btn.addEventListener("click",e=>{
                        handlers[name](e)
                        if(name==="flip")render()
                    })
                }
                render()
            }
        }""", vue)
        trace = []
        for step in remount:
            action, value = next(iter(step.items()))
            if action == "click":
                page.get_by_role("button", name=value, exact=True).click()
            elif action == "assertHidden":
                assert not page.get_by_role("button", name=value).count()
            elif action == "assertVisible":
                name = "Parent" if value.startswith("Parent") else "Child"
                actual = page.evaluate("key=>window[key].value", name.lower() + "Log")
                trace.append(name + actual + "!")
                assert trace[-1] == value, (trace, errors)
            else:
                raise AssertionError(step)
        assert not errors, errors
        runtime = "vue" if vue else "html"
        (OUT / f"remountpath-{runtime}.json").write_text(
            json.dumps({"browser": browser.version, "trace": trace}), encoding="utf8")
        print(browser.version, runtime, len(remount), trace)
        page.close()
    browser.close()
