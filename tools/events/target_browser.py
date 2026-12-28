"""Check target-only notifications in a fresh Chrome page."""
import argparse
import json

from boundary import OUT, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": 1200, "height": 600})
    clicks = page.evaluate("""()=>{
        const control = document.body.appendChild(document.createElement("input"))
        control.type = "checkbox"
        control.indeterminate = true
        const before = document.activeElement
        let order = "S", count = 0
        const phases=[]
        control.addEventListener("click", e=>{
            phases.push([control.checked, control.indeterminate])
            order+=control.checked?"C":"c"
            if (++count===1) e.preventDefault()
            control.click()
        })
        control.addEventListener("input", ()=>{order+="I"})
        control.addEventListener("change", ()=>{order+="D"})
        control.addEventListener("sample", e=>{
            order+=e.detail+(control.checked?"Y":"N")
        })
        for (const detail of ["1","2"]) {
            control.click()
            phases.push([control.checked, control.indeterminate])
            if (control.dispatchEvent(new CustomEvent("sample",{detail}))) order+="R"
        }
        const state=[order,control.checked,before===document.activeElement,count,phases]
        control.remove()
        return state
    }""")
    assert clicks == ["SC1NRCID2YR", True, True, 2,
                      [[True, False], [False, True], [True, False], [True, False]]], clicks
    activation = """traverse=>{
        const trigger = document.createElement("button")
        const box = document.createElement("input")
        box.type = "checkbox"
        box.indeterminate = true
        if (traverse) box.id = "box"
        document.body.append(trigger, box)
        let order = "", selected = false
        const outer = []
        box.onclick = event => {
            order += box.checked ? "C" : "?"
            if (order === "SC") event.preventDefault()
        }
        box.oninput = () => {order += "I"}
        box.onchange = () => {selected = box.checked; order += "D"}
        trigger.onclick = event => {
            order += "S"
            const first = traverse ? event.currentTarget.nextElementSibling : box
            first.click()
            order += !box.checked && box.indeterminate ? "N" : "?"
            outer.push(event.currentTarget === trigger)
            const second = traverse ? event.currentTarget.parentElement.children.namedItem("box") : box
            if (second !== first) throw new Error("Different checkbox")
            second.click()
            order += selected && box.checked && !box.indeterminate ? "Y" : "?"
            outer.push(event.eventPhase)
        }
        trigger.focus()
        trigger.click()
        const result = [order, outer, document.activeElement === trigger]
        trigger.remove()
        box.remove()
        return result
    }"""
    direct = page.evaluate(activation, False)
    assert direct == ["SCNCIDY", [True, 2], True], direct
    current = page.evaluate(activation, True)
    assert current == direct, current
    # A synchronous component callback forwards the original pointer event.
    # Only the nested checkbox is a second native activation target.
    emitted = page.evaluate("""()=>{
        const root = document.body.appendChild(document.createElement("div"))
        const run = root.appendChild(document.createElement("button"))
        const more = root.appendChild(document.createElement("button"))
        const check = root.appendChild(document.createElement("input"))
        check.type = "checkbox"
        let selected = false, child = "", parent = ""
        const states = []
        function receive(e, value) {
            if (e.currentTarget !== e.target || e.eventPhase !== 2) throw Error("wrong event")
            e.preventDefault()
            parent += value
        }
        root.onclick = e => parent += e.defaultPrevented ? "P" : "?"
        check.onclick = e => {
            e.stopPropagation()
            child += "C"
            if (child === "SC") e.preventDefault()
        }
        check.onchange = () => {selected = check.checked; child += "D"}
        run.onclick = e => {
            child += "S"
            check.click()
            if (selected) return receive(e,"bad")
            child += "N"
            check.click()
            child += selected ? "Y" : "?"
            receive(e,child)
        }
        more.onclick = e => {
            if (!selected) return
            check.click()
            if (!selected) for (const value of ["1","2"]) receive(e,value)
        }
        for (const button of [run, more]) {
            button.click()
            states.push([parent,check.checked])
        }
        root.remove()
        return states
    }""")
    assert emitted == [["SCNCDYP", True], ["SCNCDYP12P", False]], emitted
    loop_click = page.evaluate("""()=>{
        const trigger = document.body.appendChild(document.createElement("button"))
        const box = document.body.appendChild(document.createElement("input"))
        box.type = "checkbox"
        box.indeterminate = true
        let log = "", selected = false
        box.onclick = event => {
            log += box.checked ? "C" : "c"
            if (log === "SC") event.preventDefault()
        }
        box.oninput = () => {log += "I"}
        box.onchange = () => {selected=box.checked; log += "D"}
        trigger.onclick = event => {
            log += "S"
            let count = 0, visited = ""
            for (let i=0;i<5;i++) {
                if (i===1) continue
                box.click()
                if (!i) {
                    log += !box.checked && box.indeterminate ? "N" : "?"
                    continue
                }
                count++
                visited += selected ? "Y" : "?"
                if (selected) break
            }
            let remaining = 2
            while (remaining--) {
                box.click()
                visited += box.checked === selected ? "V" : "?"
            }
            for (;;) {
                box.click()
                if (!selected || count>2) break
                count++
            }
            log += visited
            log += count===1 && !selected && event.currentTarget===trigger && event.eventPhase===2 ? "Z" : "?"
        }
        trigger.focus()
        trigger.click()
        const result = [log,box.checked,document.activeElement===trigger]
        trigger.remove()
        box.remove()
        return result
    }""")
    assert loop_click == ["SCNCIDcIDCIDcIDYVVZ", False, True], loop_click
    branch = page.evaluate("""()=>{
        const trigger = document.createElement("button")
        const box = document.createElement("input")
        box.type = "checkbox"
        box.id = "box"
        box.indeterminate = true
        document.body.append(trigger, box)
        let order = "", selected = false
        const outer = []
        box.onclick = event => {
            order += box.checked ? "C" : "?"
            if (order === "SC") event.preventDefault()
        }
        box.oninput = () => {order += "I"}
        box.onchange = () => {selected = box.checked; order += "D"}
        trigger.onclick = event => {
            order += "S"
            if (selected) {box.click(); order += "?"}
            if (!selected) {
                const check = document.getElementById("box")
                if (check) {
                    check.click()
                    order += !box.checked && box.indeterminate ? "N" : "?"
                    if (selected) {check.click(); order += "?"}
                }
            }
            order += "J"
            outer.push(event.currentTarget === trigger)
            if (selected) order += "?"
            else {
                document.querySelector("#box").click()
                order += selected ? "A" : "?"
            }
            order += selected && box.checked && !box.indeterminate ? "Y" : "?"
            outer.push(event.eventPhase)
        }
        trigger.focus()
        trigger.click()
        const result = [order, outer, document.activeElement === trigger]
        trigger.remove()
        box.remove()
        return result
    }""")
    assert branch == ["SCNJCIDAY", [True, 2], True], branch
    nested = page.evaluate("""()=>{
        const parent=document.createElement("div")
        document.body.append(parent)
        const port=parent.appendChild(document.createElement("button"))
        port.id="port"
        let order="S"
        port.addEventListener("probe",e=>{order+="P";e.preventDefault()})
        port.addEventListener("notify",e=>{
            order+="T"
            const accepted=port.dispatchEvent(new CustomEvent("probe",{cancelable:true,detail:"deep"}))
            order+=!accepted && !e.defaultPrevented && e.currentTarget===port?"R":"?"
        })
        parent.addEventListener("notify",e=>{order+=e.defaultPrevented?"?":"B"})
        const outer=port.dispatchEvent(new CustomEvent("notify",{bubbles:true,cancelable:true}))
        order+=outer?"E":"?"
        const connected=order
        const replacement=port.cloneNode()
        replacement.addEventListener("probe",()=>{order+="!"})
        port.replaceWith(replacement)
        const stale=port.dispatchEvent(new CustomEvent("probe",{cancelable:true}))
        parent.remove()
        return [connected,order,stale]
    }""")
    # A retained browser Node still has its listeners after removal. An expired
    # Rust instance handle cannot represent that Node or its replacement.
    assert nested == ["STPRBE", "STPRBEP", False], nested
    page.evaluate("""()=>{
  const view=window
  const scope=new view.AbortController()
  const signal=scope.signal
  let order=""
  const make=()=>new view.Event("click",{bubbles:true,cancelable:true})
  view.addEventListener("click",e=>{
    const path=e.composedPath()
    order+=e.target===view && path.length===1 && path[0]===view && e.eventPhase===2?"t":
      e.target===document && path.length===2 && path[1]===view && e.eventPhase===1?"c":"?"
  },{capture:true,signal})
  view.addEventListener("click",e=>{order+=e.eventPhase===2?"T":e.eventPhase===3?"b":"?"},{signal})
  document.addEventListener("click",e=>{
    order+=e.currentTarget===document && e.eventPhase===2?"d":"?"
    if(!view.dispatchEvent(make()))order+="?"
    order+=e.currentTarget===document && e.eventPhase===2 && !e.defaultPrevented?"r":"?"
    e.preventDefault()
  },{once:true,signal})
  const accepted=document.dispatchEvent(make())
  scope.abort()
  if(accepted || order!=="cdtTrb")throw new Error("global dispatch "+order)
    }""")
    page.evaluate("""()=>{
        const media=matchMedia("(max-width:800px)")
        const controller=new AbortController()
        const records=[]
        function record(e){
            records.push({e,kind:e.constructor.name,at:e.eventPhase,
                bound:e.currentTarget===this && e.target===this,
                path:e.composedPath().length,trusted:e.isTrusted,
                flags:[e.bubbles,e.cancelable,e.composed]})
        }
        window.addEventListener("resize",record)
        media.addEventListener("change",record)
        controller.signal.addEventListener("abort",record)
        controller.abort()
        window.snapshot=()=>records.map(({e,...data})=>({...data,type:e.type,
            after:[e.eventPhase,e.currentTarget===null,e.composedPath().length]}))
    }""")
    propagation = page.evaluate("""()=>{
        const leaf=document.body.appendChild(document.createElement("button"))
        const trace=[]
        for (const [node,key] of [[window,"W"],[document,"D"],[leaf,"T"]]) {
            for (const type of ["ink","load","Load","proposal"]) {
                for(const capture of [true,false])node.addEventListener(type,e=>{
                    if(e.isTrusted)return
                    const path=e.composedPath()
                    const end=path[path.length-1]
                    trace.push([e.type,capture?key:key.toLowerCase(),e.eventPhase,
                        end===window?"W":end===document?"D":"?",e.defaultPrevented])
                    if(key==="T"&&!capture)e.preventDefault()
                },capture)
            }
        }
        const accepted=leaf.dispatchEvent(new PointerEvent("ink",{bubbles:true,cancelable:true}))
        leaf.dispatchEvent(new Event("load"))
        leaf.dispatchEvent(new Event("load",{bubbles:true}))
        document.dispatchEvent(new Event("load",{bubbles:true}))
        document.dispatchEvent(new Event("Load",{bubbles:true}))
        document.dispatchEvent(new CustomEvent("proposal",{bubbles:true}))
        return {accepted,trace}
    }""")
    assert not propagation["accepted"]
    assert propagation["trace"] == [
        ["ink","W",1,"W",False], ["ink","D",1,"W",False],
        ["ink","T",2,"W",False], ["ink","t",2,"W",False],
        ["ink","d",3,"W",True], ["ink","w",3,"W",True],
        ["load","D",1,"D",False], ["load","T",2,"D",False], ["load","t",2,"D",False],
        ["load","D",1,"D",False], ["load","T",2,"D",False], ["load","t",2,"D",False],
        ["load","d",3,"D",False],
        ["load","D",2,"D",False], ["load","d",2,"D",False],
        ["Load","W",1,"W",False], ["Load","D",2,"W",False],
        ["Load","d",2,"W",False], ["Load","w",3,"W",False],
        ["proposal","W",1,"W",False], ["proposal","D",2,"W",False],
        ["proposal","d",2,"W",False], ["proposal","w",3,"W",False],
    ], propagation
    assert page.evaluate("""()=>{
        const targets=[document,window,matchMedia("(min-width:1px)"),new AbortController().signal]
        return targets.every(target=>
            new FocusEvent("focus",{relatedTarget:target}).relatedTarget===target &&
            new MouseEvent("mouseout",{relatedTarget:target}).relatedTarget===target)
    }""")
    signal = page.evaluate("""()=>{
        const controller=new AbortController(), token=controller.signal, events=[]
        const notice=e=>{events.push([e.type,e.isTrusted,token.aborted]); e.preventDefault()}
        token.addEventListener("abort",notice)
        token.addEventListener("notice",notice,{once:true})
        const accepted=token.dispatchEvent(new Event("abort",{cancelable:true}))
        controller.abort()
        token.dispatchEvent(new Event("abort"))
        token.dispatchEvent(new Event("notice"))
        token.dispatchEvent(new Event("notice"))
        return {accepted,events}
    }""")
    assert signal == {"accepted": False, "events": [
        ["abort", False, False], ["abort", True, True],
        ["abort", False, True], ["notice", False, True],
    ]}, signal
    page.set_viewport_size({"width": 600, "height": 500})
    page.wait_for_function("snapshot().length>=3")
    trace = page.evaluate("snapshot()")
    assert len(trace) == 3, trace
    assert {row["type"]: row["kind"] for row in trace} == {
        "abort": "Event", "resize": "Event", "change": "MediaQueryListEvent"
    }, trace
    for row in trace:
        assert row["at"] == 2 and row["path"] == 1 and row["bound"], row
        assert row["trusted"] and not any(row["flags"]), row
        # Chrome 159 retains the Window context for a native resize.
        # Keep that engine observation distinct from DOM dispatch cleanup.
        expected = [2, False, 1] if row["type"] == "resize" and browser.version.startswith("159.") else [0, True, 0]
        assert row["after"] == expected, row
    OUT.mkdir(exist_ok=True, parents=True)
    (OUT / "target-browser.json").write_text(
        json.dumps({"browser": browser.version, "emitted": emitted, "loop": loop_click, "branch": branch, "direct": direct, "current": current, "clicks": clicks, "nested": nested, "trace": trace, "propagation": propagation, "signal": signal}), encoding="utf8")
    print(browser.version, [row["type"] for row in trace])
    browser.close()
