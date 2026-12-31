"""Use Vue to check declared component events that share DOM event names."""
import argparse
import json
from pathlib import Path
from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
parser.add_argument("--reactive-capture",action="store_true")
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
    page.evaluate("""()=>{
        const Emitter={
            emits:['select','click'],
            template:`<div><button @click="$emit('select',42,true)">Pick</button>
                       <button @click="$emit('click',7,false)">Activate</button></div>`
        }
        window.onceTrace=[]
        Vue.createApp({
            components:{Emitter},
            data:()=>({hidden:false}),
            methods:{both(...args){onceTrace.push(args)},first(...args){onceTrace.push(args)}},
            template:`<div v-if="!hidden"><Emitter @select="both" @select.once="first($event)"
                v-on:click.once="first($event)"/></div><button @click="hidden=!hidden">Toggle</button>`
        }).mount(document.body.appendChild(document.createElement("section")))
    }""")
    for name in ["Pick","Pick","Activate","Activate","Toggle","Toggle","Activate","Pick"]:
        page.locator("section").get_by_role("button", name=name).click()
    trace = page.evaluate("window.onceTrace")
    (OUT / "vue-component-once.json").write_text(json.dumps(trace))
    print(trace)
    assert trace == [[42, True], [42], [42, True], [7], [7], [42, True], [42]]
    page.evaluate("""()=>{
        const Emitter={
            emits:['select','click'],
            template:`<div><button @click="$emit('select',42,true)">Pick</button>
                       <button @click="$emit('click',7,false)">Activate</button></div>`
        }
        window.objectTrace=[]
        Vue.createApp({
            components:{Emitter},
            methods:{both(...args){objectTrace.push(args)},reset(){objectTrace.push([])}},
            template:`<Emitter v-on="{select:both,click:both}"/>
                      <button v-on="{click: () => reset()}">Clear</button>`
        }).mount(document.body.appendChild(document.createElement("article")))
    }""")
    for name in ["Pick", "Activate", "Pick", "Clear"]:
        page.locator("article").get_by_role("button", name=name).click()
    trace = page.evaluate("window.objectTrace")
    (OUT / "vue-object-on.json").write_text(json.dumps(trace))
    assert trace == [[42, True], [7, False], [42, True], []]
    page.evaluate("""()=>{
        const Emitter={
            emits:['select','click'],
            template:'<button @click="pick">Pick</button>',
            methods:{pick(){this.$emit('select',42,true)}}
        }
        window.namedTrace=[]
        Vue.createApp({
            components:{Emitter},
            setup(){
                const version=Vue.ref(0)
                const listeners={select:(...args)=>namedTrace.push(args)}
                const actions={click:()=>{listeners.select=(id,flag)=>namedTrace.push([flag,id]);version.value++}}
                return {listeners,actions,version}
            },
            template:'<Emitter v-on="listeners"/><button v-on="actions">Clear</button><span>{{ version }}</span>'
        }).mount(document.body.appendChild(document.createElement("aside")))
    }""")
    for name in ["Pick", "Clear", "Pick"]:
        page.locator("aside").get_by_role("button", name=name).click()
    trace = page.evaluate("window.namedTrace")
    (OUT / "vue-named-on.json").write_text(json.dumps(trace))
    assert trace == [[42, True], [True, 42]]
    page.evaluate("""()=>{
        Vue.createApp({
            data:()=>({name:"",log:""}),
            methods:{
                toggle(){this.name=this.name==="click"?"pointerdown":"click"},
                record(e){this.log+=e.type},
                once(){this.log+="!"}
            },
            template:`<button @click="toggle()">Switch</button>
                      <button @click.capture.once="once()" v-on:[name].once="record">Target</button>
                      <output>Log{{ log }}</output>`
        }).mount(document.body.appendChild(document.createElement("footer")))
    }""")
    footer = page.locator("footer")
    trace = []
    for step in json.loads(Path(__file__).with_name("dynamicon.json").read_text()):
        if "click" in step:
            footer.get_by_role("button",name=step["click"]).click()
        if "pointerUp" in step:
            footer.get_by_role("button",name="Target").click()
        if "assertVisible" in step:
            trace.append(footer.locator("output").inner_text())
            assert trace[-1] == step["assertVisible"], trace
    (OUT / "vue-dynamic-on.json").write_text(json.dumps(trace))
    page.evaluate("""()=>{
        window.commonTrace=[]
        const record=e=>commonTrace.push([e.type,e.target.id,e.currentTarget.id,
            e.eventPhase,e.bubbles,e.cancelable,e.defaultPrevented,e.isTrusted,e.timeStamp])
        Vue.createApp({
            setup:()=>({name:"click",record}),
            template:`<div id="outer" @[name].capture="record" @click="record">
                         <button id="child" @click.prevent="record">Test</button>
                      </div>`
        }).mount(document.body.appendChild(document.createElement("nav")))
    }""")
    page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => {document.querySelector('#child').click();resolve()}))")
    trace = page.evaluate("window.commonTrace")
    (OUT / "vue-common.json").write_text(json.dumps(trace))
    assert [row[:-1] for row in trace] == [
        ["click","child","outer",1,True,True,False,False],
        ["click","child","child",2,True,True,True,False],
        ["click","child","outer",3,True,True,True,False],
    ],trace
    assert len({row[-1] for row in trace}) == 1 and trace[0][-1] >= 0
    # Run the identical template and action assertions through Vue.
    for case in ["Controls","Guard"]:
        source = Path(__file__).with_name(case+".browser.html").read_text()
        script = source.split("</script>")[0].split(">",1)[1]
        exports = "log,name,start,here,outer"
        if case=="Guard":
            exports+=",stopHere,immediate,cancel,both,passive"
        page.evaluate(r"""([script,names,template])=>{
            const setup=new Function("const {ref}=Vue;"+script+"\nreturn {"+names+"}")
            Vue.createApp({setup,template}).mount(document.body.appendChild(document.createElement("main")))
        }""",[script,exports,source.split("<template>")[1].split("</template>")[0]])
        controls = page.locator("main").last
        trace = []
        for action in json.loads(Path(__file__).with_name("controls.json").read_text()):
            op,label = next(iter(action.items()))
            node = controls.get_by_text(label, exact=True)
            if op=="click":
                node.click(timeout=3000)
            else:
                assert op in ("assertVisible","assertHidden")
                assert node.count()==1 and node.is_visible()==(op=="assertVisible"), (action,controls.inner_text())
            trace.append(controls.inner_text())
        (OUT / f"vue-{case.lower()}.json").write_text(json.dumps(trace))
    source = Path(__file__).with_name("Path.browser.html").read_text()
    page.evaluate("""template=>{
        window.routeTrace=[]
        Vue.createApp({
            data:()=>({log:""}),
            methods:{record(e){
                const route=e.composedPath()
                const at=route.indexOf(e.currentTarget)
                const ids=route.slice(0,3).map(node=>node.id)
                route.splice(0)
                const next=e.composedPath()
                routeTrace.push([at,ids,next[0]===e.target,next[at]===e.currentTarget])
                window.lastRouteEvent=e
            }},
            template
        }).mount(document.body.appendChild(document.createElement("aside")))
    }""",source.split("<template>")[1].split("</template>")[0])
    for _ in range(2):
        page.locator("#leaf").click()
        assert page.evaluate("lastRouteEvent.composedPath().length") == 0
    trace = page.evaluate("window.routeTrace")
    (OUT / "vue-path.json").write_text(json.dumps(trace))
    assert trace == [[at,["leaf","","panel"],True,True] for at in [2,0,1,2]*2],trace
    # Use actual mouse edges. A programmatic click has no pointer coordinates.
    cases=["DynamicOn", "Middle", "SnapshotChoice", "Implicit", "ModelInput", "InputVeto"]
    if args.reactive_capture:
        cases.append("ReactiveCapture")
    for fixture in cases:
        page = browser.new_page()
        page.set_content("<style>body{margin:0}window,button{display:block}</style><main></main>")
        page.add_script_tag(path=str(VUE))
        source = Path(__file__).with_name(fixture+".browser.html").read_text()
        setup = source.split("</script>")[0].split(">", 1)[1]
        template = source.split("<template>")[1].split("</template>")[0]
        exports = {"DynamicOn":"name,log,toggle,record,once", "Middle":"count,press",
                   "SnapshotChoice":"log,accepted,record,choice","Implicit":"name,log,record","ModelInput":"title,log,before,capture,see","ReactiveCapture":"title,log,see","InputVeto":"title,log,block,seen"}[fixture]
        page.evaluate(r"""([script,template,names])=>{
            const setup=new Function("const {ref}=Vue;"+script+"\nreturn {"+names+"}")
            Vue.createApp({setup,template}).mount("main")
        }""",[setup,template,exports])
        trace=[]
        scenario="modelinput" if fixture=="ReactiveCapture" else fixture.lower()
        for action in json.loads(Path(__file__).with_name(scenario+".json").read_bytes()):
            key,value=next(iter(action.items()))
            if key=="focus":
                page.get_by_label(value).focus()
            elif key=="type":
                page.keyboard.type(value)
            elif key=="key":
                page.keyboard.press(value)
            elif key=="pointerDown":
                page.mouse.move(*value)
                page.mouse.down()
            elif key=="pointerUp":
                page.mouse.up()
            elif key=="auxClick":
                page.mouse.click(*value["point"],button={1:"middle",2:"right"}[value["button"]])
            elif key=="click":
                role="checkbox" if fixture=="SnapshotChoice" else "button"
                page.get_by_role(role,name=value).click()
            else:
                assert key=="assertVisible"
                texts=page.locator("main text").all_inner_texts()
                assert value in texts,(fixture,action,texts)
                trace.append(value)
        (OUT / f"vue-{fixture}.json").write_text(json.dumps(trace))
        page.close()
    browser.close()
