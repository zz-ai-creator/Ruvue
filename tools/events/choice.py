"""Compare checkbox preactivation, rollback and input/change in HTML and Vue."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def record(browser, vue, activation="pointer"):
    page = browser.new_page()
    page.set_content('<main id="app"><input type="checkbox" id="box"></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
        assert page.evaluate("Vue.version") == "3.5.22"
    page.evaluate("""vue=>{
        window.trace=[];
        window.models=[];
        const read=e=>trace.push([e.type,e.target.checked,e.target.indeterminate]);
        if(vue){
            for(const type of ['click','input','change'])box.setAttribute('v-on:'+type,'read');
            box.setAttribute('v-on:click.prevent.once','cancel');
            box.setAttribute('v-model','flag');
            Vue.createApp({
                data(){return {flag:false}},
                methods:{
                    read(e){read(e);models.push([e.type,e.target.checked,this.flag])},
                    cancel(){}
                }
            }).mount('#app');
        }else{
            for(const type of ['click','input','change'])box.addEventListener(type,read);
            box.addEventListener('click',e=>e.preventDefault(),{once:true});
        }
        box.addEventListener("keyup", e=>{
            if(e.key==="a")e.currentTarget.click()
        })
        box.indeterminate=true;
    }""", vue)
    page.focus("#box")
    for _ in range(3):
        if activation == "pointer":
            page.click("#box")
        elif activation == "keyboard":
            page.keyboard.press("a")
        else:
            page.evaluate('box.dispatchEvent(new KeyboardEvent("keyup",{key:"a"}))')
        page.evaluate("trace.push(['after',box.checked,box.indeterminate])")
    result = page.evaluate("trace")
    if vue:
        models = page.evaluate("models")
        (OUT / ("choice-model.json" if activation == "pointer" else f"choice-{activation}-model.json")).write_text(json.dumps(models))
        assert models == [
            ["click", True, False], ["click", True, False],
            ["input", True, False], ["change", True, True],
            ["click", False, True], ["input", False, True], ["change", False, False],
        ], models
    page.close()
    return result


def radio(browser, vue):
    page = browser.new_page()
    page.set_content('<main id="app"><input type="radio" name="pick" value="A">'
                     '<input type="radio" name="pick" value="B"></main>')
    if vue:
        page.add_script_tag(path=str(VUE))
    page.evaluate("""vue=>{
        window.trace=[];
        const read=e=>trace.push([e.type,e.target.value,e.target.checked]);
        for (const box of document.querySelectorAll("input")) {
            for (const type of ["click","input","change"]) {
                if(vue) box.setAttribute("v-on:"+type,"read");
                else box.addEventListener(type,read);
            }
            if(vue) box.setAttribute("v-model","picked");
            if(box.value==="B"){
                if(vue) box.setAttribute("v-on:click.prevent.once","cancel");
                else box.addEventListener("click",e=>e.preventDefault(),{once:true});
            }
        }
        if(vue) Vue.createApp({data(){return {picked:""}},methods:{read,cancel(){}}}).mount("#app");
    }""", vue)
    for key in "ABABB":
        page.click(f"input[value={key}]")
        page.evaluate("trace.push(['after',document.querySelector('input:checked').value])")
    page.keyboard.press("ArrowLeft")
    page.evaluate("trace.push(['focus',document.activeElement.value])")
    result = page.evaluate("trace")
    page.close()
    return result


def dispatch_interfaces(browser):
    page = browser.new_page()
    page.set_content('<input type="checkbox" id="box">')
    trace = page.evaluate("""()=>{
        const log=[];
        for (const type of ["click","input","change"]) {
            box.addEventListener(type,e=>log.push([type,box.checked,e.isTrusted,e.composed]));
        }
        for(const Ctor of [Event,MouseEvent,PointerEvent])box.dispatchEvent(new Ctor("click"));
        box.disabled=true;
        box.click();
        box.dispatchEvent(new MouseEvent("click"));
        return log
    }""")
    expected = [["click", False, False, False]]
    for checked in (True, False, True):
        expected.extend([["click", checked, False, False],
                         ["input", checked, True, True],
                         ["change", checked, True, False]])
    (OUT / "choice-interfaces.json").write_text(json.dumps(trace))
    assert trace == expected, trace
    page.close()


def dispatch_radio(browser):
    page = browser.new_page()
    page.set_content('<main id="app"><input type="radio" name="pick" value="A" id="first">'
                     '<input type="radio" name="pick" value="B" id="second"></main>')
    page.add_script_tag(path=str(VUE))
    trace = page.evaluate("""async()=>{
        let trace="";
        for (const el of [first,second])el.setAttribute("v-model","picked");
        second.setAttribute("v-on:click","read");
        second.setAttribute("v-on:click.prevent.once","cancel");
        second.setAttribute("v-on:input","input");
        second.setAttribute("v-on:change","change");
        const vm=Vue.createApp({data(){return {picked:"A"}},methods:{
            read(e){trace+=e.target.checked&&!first.checked?"B":"X"},
            cancel(){trace+="P"},
            input(){trace+="I"+this.picked},
            change(){trace+="C"+this.picked}
        }}).mount("#app");
        // Model a later user action. Vue drops subsequent handlers when
        // event._vts is no later than the invoker registration timestamp.
        await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
        const ok=second.dispatchEvent(new MouseEvent("click",{cancelable:true,bubbles:true}));
        trace+=!ok && first.checked && !second.checked?"R":"X";
        second.dispatchEvent(new PointerEvent("click"));
        second.dispatchEvent(new MouseEvent("click"));
        trace+=second.checked && !first.checked?"T":"X";
        return [trace,vm.picked]
    }""")
    (OUT / "dispatch-radio.json").write_text(json.dumps(trace))
    assert trace == ["BPRBIACBBT", "B"], trace
    page.close()


def element_click(browser):
    page = browser.new_page()
    page.set_content('<button id="locked" disabled>Locked</button><input id="box" type="checkbox">')
    result = page.evaluate("""() => {
        const trace = [];
        const box = document.getElementById('box');
        const locked = document.getElementById('locked');
        locked.onclick = () => trace.push('X');
        box.onclick = e => {
            trace.push(e instanceof PointerEvent && !e.isTrusted && e.pointerId === -1 &&
                e.bubbles && e.cancelable && e.composed && e.target.checked ? 'P' : 'X');
            e.currentTarget.click();
            if (trace.length === 1) e.preventDefault();
        };
        box.oninput = () => trace.push('I');
        box.onchange = () => trace.push(box.checked ? 'C' : 'X');
        locked.click();
        const first = box.click();
        trace.push(box.checked ? 'X' : 'R');
        box.click();
        trace.push(box.checked ? 'T' : 'X');
        return [trace.join(''), first === undefined, document.activeElement === document.body];
    }""")
    assert result == ["PRPICT", True, True], result
    print("element.click", result)
    page.close()


def disabled_boundary(browser):
    page = browser.new_page()
    page.set_content('<main id="root"><button id="control" disabled>'
                     '<span id="leaf">item</span></button></main>')
    page.evaluate("""() => {
        window.trace = [];
        for (const node of document.querySelectorAll('[id]')) {
            for (const capture of [true, false]) {
                node.addEventListener('click', () => trace.push(node.id), capture);
            }
        }
    }""")
    page.locator("#leaf").click(force=True)
    assert page.evaluate("trace.splice(0)") == ["leaf", "leaf"]
    page.evaluate("document.querySelector('#control').click()")
    assert page.evaluate("trace.splice(0)") == []
    path = ["root", "control", "leaf", "leaf", "control", "root"]
    page.evaluate("document.querySelector('#leaf').click()")
    assert page.evaluate("trace.splice(0)") == path
    page.evaluate("""document.querySelector('#leaf').dispatchEvent(
        new PointerEvent('click', {bubbles: true}))""")
    assert page.evaluate("trace.splice(0)") == path
    page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        dispatch_radio(browser)
        dispatch_interfaces(browser)
        element_click(browser)
        disabled_boundary(browser)
        traces = [record(browser, vue) for vue in [False, True]]
        (OUT / "choice.json").write_text(json.dumps(traces))
        expected = [["click", True, False], ["after", False, True]]
        for checked in (True, False):
            expected.extend([[kind, checked, False] for kind in ("click", "input", "change", "after")])
        assert traces[0] == traces[1] == expected, traces
        for activation in ("keyboard", "dispatch"):
            clicks = [record(browser, vue, activation) for vue in (False, True)]
            (OUT / f"choice-{activation}.json").write_text(json.dumps(clicks))
            assert clicks == traces, (activation, clicks)
        print(browser.version, traces[0])
        radios = [radio(browser, vue) for vue in (False, True)]
        (OUT / "radio.json").write_text(json.dumps(radios))
        expected = []
        for i, key in enumerate("ABABB"):
            expected.append(["click", key, True])
            if i in (0, 3):
                expected.extend([[kind, key, True] for kind in ("input", "change")])
            expected.append(["after", "A" if i < 3 else "B"])
        expected.extend([[kind, "A", True] for kind in ("click", "input", "change")])
        expected.append(["focus", "A"])
        assert radios[0] == radios[1] == expected, radios
        print(browser.version, radios[0])
        browser.close()
