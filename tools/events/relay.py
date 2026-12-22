"""Check synchronous component forwarding against real Vue and browser input."""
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
        window.trace=[]
        const Field={
            props:['modelValue'], emits:['change','update:modelValue','editing'],
            computed:{model:{
                get(){return this.modelValue},
                set(v){this.$emit('update:modelValue',v)}
            }},
            template:`<input id="name" v-model="model"
                @beforeinput="$emit('editing',$event)"
                @input="$emit('change',$event,$event.target.value)">`
        }
        const Relay={
            emits:['forward'], data:()=>({name:'click'}),
            template:`<button id="target" @[name]="$emit('forward',$event)">Target</button>
                <button @click="name='pointerdown'">Swap</button>`
        }
        Vue.createApp({
            components:{Field,Relay}, data:()=>({value:''}),
            methods:{
                guard(e){if(e.data==='X')e.preventDefault()},
                record(e,v){trace.push([e.type,v,this.value,e.target===e.currentTarget,
                    e instanceof InputEvent,e===window.lastInput])},
                commit(e){trace.push([e.type,e.target.value])},
                forward(e){trace.push([e.type,e.currentTarget.id,e instanceof PointerEvent])}
            },
            template:`<div @change="commit"><Field v-model="value" @change="record"
                @editing="guard"/></div><button>Next</button><Relay @forward="forward"/>`
        }).mount('main')
        document.addEventListener('input',e=>window.lastInput=e,true)
    }""")
    page.locator("#name").press_sequentially("AXB")
    page.get_by_role("button", name="Next").focus()
    for name in ("Target", "Swap", "Target"):
        page.get_by_role("button", name=name).click()
    trace = page.evaluate("window.trace")
    (OUT / "relay.json").write_text(json.dumps(trace), encoding="utf-8")
    print(browser.version, trace)
    assert trace == [
        ["input", "A", "A", True, True, True],
        ["input", "AB", "AB", True, True, True],
        ["change", "AB"], ["click", "target", True], ["pointerdown", "target", True],
    ], trace
    phases = page.evaluate("""()=>{
        const outer=document.createElement('div'), target=document.createElement('button')
        outer.append(target)
        document.body.append(outer)
        let previous, rows=[]
        function record(event){
            if(event.eventPhase===1){
                if(previous) rows.push([previous===event,previous.currentTarget,previous.eventPhase,
                    previous.composedPath().length])
                previous=event
            }
            rows.push([event.eventPhase,previous===event,event.target===target])
        }
        outer.addEventListener('click',record,true)
        target.addEventListener('click',record)
        outer.addEventListener('click',record)
        target.click()
        target.click()
        return rows
    }""")
    path = [[phase, True, True] for phase in (1, 2, 3)]
    assert phases == path + [[False, None, 0, 0]] + path, phases
    print("DOM event identity", phases)
    browser.close()
