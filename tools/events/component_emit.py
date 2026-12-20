"""Use Vue to check declared component events that share DOM event names."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("<main></main>")
    page.add_script_tag(path=str(VUE))
    assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""()=>{
        const Emitter={
            emits:['select','click'],
            template:`<div><button @click="$emit('select',42,true)">Pick</button>
                       <button @click="$emit('click',7,false)">Activate</button></div>`
        }
        window.log=[]
        Vue.createApp({
            components:{Emitter},
            methods:{both(...args){log.push(args)},first(...args){log.push(args)}},
            template:'<Emitter @select="both" v-on:click="first($event)"/>'
        }).mount('main')
    }""")
    for name in ["Pick", "Activate", "Pick"]:
        page.get_by_role("button", name=name).click()
    trace = page.evaluate("window.log")
    print(browser.version, trace)
    (OUT / "vue-component-emit.json").write_text(json.dumps(trace))
    assert trace == [[42, True], [7], [42, True]]
    browser.close()
