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
        json.dumps({"browser": browser.version, "trace": trace, "propagation": propagation, "signal": signal}), encoding="utf8")
    print(browser.version, [row["type"] for row in trace])
    browser.close()
