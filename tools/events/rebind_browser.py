"""Verify listener identity across a sibling insertion in HTML and Vue 3."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright


def replay(browser, vue, template, script, steps):
    page = browser.new_page(offline=True)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_content("<!doctype html><main>" + template + "</main>")
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue => {
        const ref = vue ? Vue.ref : value => ({value})
    """ + script + """
        const dynamic = typeof toggle === "function"
        const node = document.getElementById("target")
        if (vue) {
            Vue.createApp({setup(){return dynamic ? {kind,toggle,fire,insert,shown,first,record} : {bind,fire,insert,remove,shown,record}}}).mount("main")
        } else {
            const before = document.querySelector("span")
            before.remove()
            if (dynamic) {
                node.addEventListener("notify",first,{once:true})
                node.addEventListener(kind.value,record)
            } else node.addEventListener("notify",record)
            const actions = dynamic ? {
                Fire:fire,
                Switch(){
                    node.removeEventListener(kind.value,record)
                    toggle()
                    node.addEventListener(kind.value,record)
                },
                Insert(){insert(); if(shown.value) node.before(before); else before.remove()}
            } : {Bind:bind, Fire:fire, Remove:remove,
                Insert(){insert(); target().before(before)}}
            for (const el of document.querySelectorAll("button:not(#target)"))
                el.addEventListener("click",actions[el.textContent])
        }
        const lookup = () => document.getElementById("target")
        const initial = lookup()
        window.readProbe = () => ["Log"+log.value, initial===lookup(),
            lookup().previousElementSibling.textContent==="Before"]
    }""", vue)
    trace = []
    inserted = False
    for step in steps:
        action, value = next(iter(step.items()))
        if action == "click":
            page.get_by_role("button", name=value, exact=True).click()
            inserted ^= value == "Insert"
        elif action == "tree":
            row = page.evaluate("readProbe()")
            assert row[1:] == [True, inserted], row
            trace.append(row)
        elif action == "assertVisible":
            assert trace[-1][0] == value, (trace, errors)
        else:
            raise AssertionError(step)
    assert not errors, errors
    version = page.evaluate("Vue.version") if vue else None
    page.close()
    return version, trace


def replay_once(browser, here):
    fixture = (here / "RebindOnce.rv").read_text(encoding="utf8")
    template = fixture.split("<template", 1)[1].split(">", 1)[1].rsplit("</template>", 1)[0]
    styles = fixture.split("<style scoped>", 1)[1].split("</style>", 1)[0]
    steps = json.loads((here / "rebindonce.json").read_bytes())
    page = browser.new_page(offline=True)
    page.set_content("<!doctype html><style>body{margin:0}main{display:flex;flex-direction:column}"
                     + styles + "</style><main>" + template + "</main>")
    page.add_script_tag(path=str(VUE))
    page.evaluate("""()=>{
        Vue.createApp({
            data:()=>({shown:false,hidden:false,name:"",log:""}),
            methods:{
                insert(){this.shown=!this.shown}, mount(){this.hidden=!this.hidden},
                toggle(){this.name=this.name==="click"?"pointerdown":"click"},
                once(){this.log+="F"}, record(ty){this.log+=ty}
            }
        }).mount("main")
        window.firstTarget=document.querySelector("#target")
    }""")
    trace = []
    for step in steps:
        action, value = next(iter(step.items()))
        if action == "click":
            page.get_by_role("button", name=value, exact=True).click()
        elif action == "pointerDown":
            page.mouse.move(*value)
            assert page.evaluate("([x,y])=>document.elementFromPoint(x,y).id", value) == "target"
            page.mouse.down()
        elif action == "pointerUp":
            page.mouse.move(*value)
            page.mouse.up()
        elif action == "tree":
            trace.append(page.evaluate("""()=>[document.querySelector("text").textContent,
                                                document.querySelector("#target")===firstTarget]"""))
        elif action == "assertVisible":
            assert trace[-1][0] == value, trace
        else:
            raise AssertionError(step)
    assert [row[1] for row in trace] == [True] * 4 + [False]
    result = {"browser": browser.version, "vue": page.evaluate("Vue.version"), "trace": trace}
    page.close()
    return result


def replay_dialog(browser, here):
    fixture = (here / "RebindDialog.rv").read_text(encoding="utf8")
    # The browser uses showModal() for the initially open native dialog.
    markup = fixture.split("<template", 1)[1].split(">", 1)[1].rsplit("</template>", 1)[0]
    markup = markup.replace(' v-model="shown"', '')
    steps = json.loads((here / "rebinddialog.json").read_bytes())
    rows={}
    for vue in [False, True]:
        page=browser.new_page(offline=True)
        page.set_content('<!doctype html><main>'+markup+'</main>')
        if vue:page.add_script_tag(path=str(VUE))
        page.evaluate("""vue=>{
            const data={added:false,log:""}
            const methods={
                insert(){this.added=true}, block(){this.log+="B"},
                closed(){this.log+="C"}, focused(){this.log+="F"},
                show(){document.getElementById("modal").showModal()}
            }
            if(vue) window.model=Vue.createApp({data:()=>data,methods}).mount("main")
            else {
                window.model=data
                const m=document.getElementById("modal"), before=document.querySelector("span")
                before.remove()
                m.querySelector("button").onclick=()=>{methods.insert.call(data);m.before(before)}
                m.addEventListener("cancel",ev=>{ev.preventDefault();methods.block.call(data)},{once:true})
                m.addEventListener("close",()=>methods.closed.call(data))
                document.querySelector(".bar button").onfocus=()=>methods.focused.call(data)
            }
            const modal=document.getElementById("modal")
            window.readProbe=()=>[modal===document.getElementById("modal"),modal.open,model.log,
                !!document.querySelector("span"),document.activeElement.tagName]
            modal.showModal()
        }""",vue)
        result=[]
        for step in steps:
            if 'click' in step:page.get_by_role('button',name=step['click'],exact=True).click()
            if 'key' in step:page.keyboard.press(step['key'])
            if 'assertFocused' in step:
                assert page.evaluate("document.activeElement.textContent") == step["assertFocused"]
            if 'assertVisible' in step:
                assert 'Log' + result[-1][2] + '!' == step['assertVisible']
            if 'tree' in step:
                if len(result)==3:page.wait_for_function("model.log.includes('C')",timeout=2000)
                result.append(page.evaluate('readProbe()'))
        rows[page.evaluate('Vue.version') if vue else 'html']=result
        page.close()
    html = rows.pop("html")
    [(version, trace)] = rows.items()
    assert version.startswith("3.") and trace == html
    assert [r[:4] for r in trace] == [
        [True, True, "", False], [True, True, "", True],
        [True, True, "B", True], [True, False, "BC", True],
    ]
    return {"browser": browser.version, "vue": version, "html": html, "trace": trace}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    here = Path(__file__).parent
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        results = {}
        for name in ("Rebind", "RebindDynamic"):
            fixture = (here / f"{name}.browser.html").read_text(encoding="utf8")
            template = fixture.split("<div data-viewport", 1)[1].split(">", 1)[1].split("<text>", 1)[0]
            script = fixture.split('<script>', 1)[1].split("</script>", 1)[0]
            steps = json.loads((here / f"{name.lower()}.json").read_bytes())
            _, html = replay(browser, False, template, script, steps)
            vue, trace = replay(browser, True, template, script, steps)
            assert trace == html and vue.startswith("3.")
            results[name] = {"browser": browser.version, "vue": vue, "html": html, "trace": trace}
        results["RebindOnce"] = replay_once(browser, here)
        results["RebindDialog"] = replay_dialog(browser, here)
        browser.close()
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "rebind-browser.json").write_text(json.dumps(results, indent=2), encoding="utf8")
    print(json.dumps(results))


if __name__ == "__main__":
    main()
