"""Check mixed grid event phases and optional ARIA state against real keyboard input."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
here = Path(__file__).parent
OUT.mkdir(exist_ok=True, parents=True)
steps = json.loads((here / "adaptergrid.json").read_bytes())
source = (here / "AdapterGridJS.rv").read_text(encoding="utf8")
listeners = source[source.index("let previous"):source.index("</script>")]
template = (here / "AdapterGridChild.rv").read_text(encoding="utf8").split("<template>")[1].split("</template>")[0]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    for runtime in ("html", "vue"):
        page = browser.new_page()
        page.set_content('<main id="app"></main>')
        if runtime == "vue":
            page.add_script_tag(path=VUE)
        page.evaluate("""({template,vue}) => {
            const root = document.querySelector("main")
            const log = vue ? Vue.ref("") : {value:""}
            """ + listeners + """
            if (vue) {
                const Child = {
                    template, data:()=>({phase:0}),
                    computed:{selected(){return [null,false,true][this.phase]}},
                    methods:{advance(){this.phase=(this.phase+1)%3}}
                }
                Vue.createApp({components:{Child},setup:()=>({capture,bubble}),
                    template:'<div @keydown.capture="capture" @keydown="bubble"><Child/></div>'
                }).mount(root)
            } else {
                root.innerHTML=template.replaceAll(' :aria-selected="selected"','')
                    .replace(' @keydown.enter.prevent="advance()"','')
                root.addEventListener("keydown",capture,true)
                root.addEventListener("keydown",bubble)
                const cell=document.getElementById("cell")
                let phase=0
                cell.addEventListener("keydown",e=>{
                    if(e.key!=="Enter")return
                    e.preventDefault()
                    phase=(phase+1)%3
                    for(const el of [cell,document.getElementById("row")]){
                        if(!phase)el.removeAttribute("aria-selected")
                        else el.setAttribute("aria-selected",String(phase===2))
                    }
                })
            }
            window.read=()=>({
                log:"Script"+log.value+"!",
                focus:document.activeElement.textContent,
                attrs:["row","cell","plain"].map(id=>document.getElementById(id).getAttribute("aria-selected"))
            })
        }""", {"template":template,"vue":runtime=="vue"})
        trace, states = [], []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "key":
                page.keyboard.press(value)
            state = page.evaluate("read()")
            if action == "assertVisible":
                assert state["log"] == value, state
            elif action == "assertFocused":
                assert state["focus"] == value, state
            elif action == "tree":
                states.append(state["attrs"])
            trace.append(dict(step=step,state=state))
        assert states == [[v,v,None] for v in (None,"false","true",None,"false")], states
        (OUT / f"grid-{runtime}.json").write_text(json.dumps(trace,indent=2))
        print(runtime,browser.version,len(trace),trace[-1]["state"]["log"])
        page.close()
    browser.close()
