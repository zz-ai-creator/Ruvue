"""Compare observed browser dispatch flags against the generated registry."""
import argparse
import json
from boundary import OUT, sync_playwright
from matrix import ROOT

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
args = parser.parse_args()
registry = json.loads((ROOT / "docs/reference/capabilities.json").read_text(encoding="utf8"))
expected = {e["name"]:e["composed"] for e in registry["eventContract"]["events"]}
assert len(expected)==len(registry["eventContract"]["events"])==74 and all(type(x) is bool for x in expected.values())
OUT.mkdir(exist_ok=True, parents=True)
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page()
    page.set_content("""
    <style>
    #box{width:180px;height:60px;overflow:auto}
    #box div{height:300px}
    #src,#dst{width:100px;height:60px;display:inline-block}
    @keyframes fade{from{opacity:0}to{opacity:1}}
    </style>
    <details><summary>More</summary>Body</details>
    <input id="editor"><input type="checkbox" id="check">
    <form><input required><button>Send</button></form>
    <div id="box"><div>Scroll</div></div>
    <div id="src" draggable="true">Drag</div><div id="dst">Drop</div>
    <dialog>Dialog</dialog>
    """)
    page.evaluate("""names=>{
        window.observed={}
        for(const name of names) window.addEventListener(name,e=>{
            (observed[name]??=[]).push(e.composed)
        },true)
        for(const name of ['pointerenter','pointerleave','mouseenter','mouseleave']){
            document.querySelector('#editor').addEventListener(name,e=>(observed[name]??=[]).push(e.composed))
        }
        const editor=document.querySelector('#editor')
        editor.addEventListener("auxclick",e=>(observed.auxclick??=[]).push(e.composed))
        editor.onpointerdown=e=>editor.setPointerCapture(e.pointerId)
        editor.oncontextmenu=e=>e.preventDefault()
        document.querySelector('form').onsubmit=e=>e.preventDefault()
        document.querySelector('#src').ondragstart=e=>e.dataTransfer.setData("text/plain","test")
        document.querySelector('#dst').ondragover=e=>e.preventDefault()
    }""", list(expected))
    page.click("summary")
    page.click("#editor")
    cdp=page.context.new_cdp_session(page)
    cdp.send("Input.imeSetComposition",{"text":"abc","selectionStart":3,"selectionEnd":3})
    cdp.send("Input.insertText",{"text":"abc"})
    page.keyboard.press("a")
    page.keyboard.press("Control+a")
    page.hover("#check")
    page.click("#check")
    page.dblclick("#box")
    page.click("#editor",button="middle")
    page.click("#box",button="right")
    page.mouse.wheel(0,40)
    page.click("button")
    page.fill("form input","OK")
    page.click("button")
    page.drag_and_drop("#src","#dst")
    page.hover("#src")
    page.mouse.down()
    page.hover("#dst")
    page.hover("summary")
    page.mouse.up()
    page.evaluate("document.querySelector('dialog').showModal()")
    page.keyboard.press("Escape")
    page.wait_for_function("observed.cancel && observed.close")
    page.evaluate("""()=>{
        const form=document.querySelector('form')
        new FormData(form)
        form.reset()
        const dialog=document.querySelector('dialog')
        dialog.showModal()
        dialog.close()
        const box=document.querySelector('#box')
        box.style.animation="fade 40ms linear 2"
        box.style.transition="width 50ms"
        box.style.width="200px"
        const img=document.createElement('img')
        document.body.append(img)
        img.src='data:image/png,invalid'
        const ok=document.createElement('img')
        ok.onload=e=>(observed.load??=[]).push(e.composed)
        document.body.append(ok)
        ok.src='data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg"/>'
    }""")
    page.wait_for_function("observed.animationend && observed.toggle && observed.close && observed.error")
    page.evaluate("""()=>{
        const box=document.querySelector('#box')
        box.style.animation='fade 5s linear'
        box.style.transition="width 5s"
        box.style.width='170px'
    }""")
    page.wait_for_function("observed.animationstart.length>=2 && observed.transitionstart.length>=2")
    page.evaluate("""()=>{
        const box=document.querySelector('#box')
        box.style.animation="none"
        box.style.transition="none"
    }""")
    page.wait_for_function("observed.transitioncancel && observed.animationcancel")
    page.evaluate("""()=>{
        const query=document.createElement("input")
        query.type="search"
        query.value="query"
        document.body.append(query)
        query.focus()
    }""")
    page.keyboard.press("Escape")
    page.wait_for_function("observed.search")
    size = page.viewport_size
    assert size
    count = page.evaluate("observed.resize?.length ?? 0")
    page.set_viewport_size(dict(width=size["width"]+32, height=size["height"]+8))
    page.wait_for_function("n => observed.resize?.length > n",arg=count)
    trace = page.evaluate("observed")
    report = {"browser":browser.version,"observed":trace,"unobserved":sorted(expected.keys()-trace.keys())}
    (OUT/"composed.json").write_text(json.dumps(report,indent=2))
    browser.close()
required = {"resize","search","click","pointerdown","pointerenter","focus","blur","input","change","toggle",
            "submit","formdata","invalid","dragstart","drop","close","animationend"}
assert required<=trace.keys(), required-trace.keys()
delta = {name:(expected[name],sorted(set(values))) for name,values in trace.items()
         if set(values)!={expected[name]}}
print(report["browser"],len(trace),"observed",report["unobserved"],"unobserved")
assert not delta,delta
