"""Replay the mixed keyboard fixture in HTML and Vue using real browser keys."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads((here / "adapteractive.json").read_bytes())
parent = (here / "AdapterActiveJS.rv").read_text(encoding="utf8")
listeners = parent[parent.index("let previous"):parent.index("</script>")]
palette = (here / "AdapterPalette.rv").read_text(encoding="utf8").split("<template>")[1].split("</template>")[0]
palette = palette.replace("<text>", "<output>").replace("</text>", "</output>")
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content('<main id="app"></main>')
        if runtime == "vue":
            page.add_script_tag(path=VUE)
        page.evaluate("""({palette,vue}) => {
            const root = document.querySelector("main")
            const log = vue ? Vue.ref("") : {value:""}
            """ + listeners + """
            let child = "", menu = false
            function read(e) {
                if (e.key !== "Enter") return
                e.preventDefault()
                const el = e.currentTarget.querySelector(".option")
                if (document.activeElement !== e.currentTarget ||
                    e.currentTarget.getAttribute("aria-activedescendant") !== el.id) throw Error("active")
                const selected = el.getAttribute("aria-selected"), checked = el.getAttribute("aria-checked")
                child += selected === "true" && checked === null ? "S" :
                    checked === "false" && selected === null ? "C" : "X"
            }
            if (vue) {
                const Palette = {template:palette, data:()=>({menu:false,log:"",active:"blue"}),
                    computed:{owner(){return this.menu?"menu":"listbox"}, item(){return this.menu?"menuitemcheckbox":"option"},
                    selected(){return this.menu?null:true},checked(){return this.menu?false:null}},
                    methods:{toggle(){this.menu=!this.menu}, read(e){read(e);this.log=child}}}
                Vue.createApp({components:{Palette},setup:()=>({capture,bubble,log}),
                    template:'<div @keydown.capture="capture" @keydown="bubble"><Palette/></div><output>Script{{ log }}!</output>'}).mount(root)
            } else {
                root.innerHTML='<button>Toggle</button><div id="owner" tabindex="0" aria-label="Colors" aria-activedescendant="blue"><div role="group" aria-labelledby="heading"><span id="heading">Palette</span><div id="blue" class="option">Blue</div></div></div><button>After</button>'
                const owner=root.querySelector("#owner"), item=root.querySelector("#blue")
                const show=()=>{
                    owner.role=menu?"menu":"listbox";item.role=menu?"menuitemcheckbox":"option"
                    item.removeAttribute(menu?"aria-selected":"aria-checked")
                    item.setAttribute(menu?"aria-checked":"aria-selected",String(!menu))
                }
                show()
                root.querySelector("button").onclick=()=>{menu=!menu;show()}
                root.addEventListener("keydown",capture,true)
                root.addEventListener("keydown",bubble)
                owner.addEventListener("keydown",read)
            }
            window.logs=()=>vue?Array.from(root.querySelectorAll("output"),e=>e.textContent):["Log "+child+"!","Script"+log.value+"!"]
        }""", {"palette":palette,"vue":runtime=="vue"})
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "key":
                page.keyboard.press(value)
            state = page.evaluate("""() => {
                const item = document.getElementById("blue"), a = document.activeElement
                return {focus:a.getAttribute("aria-label")||a.textContent, logs:logs(),
                  attrs:[document.getElementById("owner").role,item.role,item.ariaSelected,item.ariaChecked]}
            }""")
            if action == "assertVisible":
                assert value in state["logs"], state
            elif action == "assertFocused":
                assert state["focus"] == value, state
            elif action == "tree":
                assert state["attrs"] == (["menu","menuitemcheckbox",None,"false"] if state["logs"][0]=="Log SC!" else ["listbox","option","true",None])
            trace.append(dict(step=step,state=state))
        (OUT / f"active-{runtime}.json").write_text(json.dumps(trace,indent=2))
        print(runtime, browser.version, len(trace), trace[-1]["state"]["logs"])
        page.close()
    browser.close()
