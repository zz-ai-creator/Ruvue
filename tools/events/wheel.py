"""Compare browser wheel cancellation and CSS pixel deltas at three scales."""
import argparse
import json
from pathlib import Path

from boundary import OUT, VUE, sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", required=True)
parser.add_argument("--native-scale", action="store_true", help="Use Chromium process scale instead of CDP device emulation")
args = parser.parse_args()
OUT.mkdir(exist_ok=True, parents=True)
checks = [s["assertVisible"] for s in json.loads(Path(__file__).with_name("wheel.json").read_text()) if "assertVisible" in s]
failures=[]
with sync_playwright() as pw:
    for scale in (1, 1.25, 2):
        flags = [f"--force-device-scale-factor={scale}"] if args.native_scale else []
        browser = pw.chromium.launch(executable_path=args.browser,args=flags)
        for runtime in ("html","vue"):
            page = browser.new_page(no_viewport=True) if args.native_scale else browser.new_page(device_scale_factor=scale)
            assert page.evaluate("devicePixelRatio")==scale
            page.set_content("""<style>body{margin:0}#panel{width:200px;height:80px;overflow:auto}
            #content{width:400px;height:280px}</style>
            <main><div @wheel="seen"><div id="panel" @wheel.prevent.once="block" @scroll="scroll">
            <div id="content"></div></div></div></main>""")
            if runtime=="vue":
                page.add_script_tag(path=str(VUE))
                assert page.evaluate("Vue.version")=="3.5.22"
            page.evaluate("""runtime=>{
                window.trace="Log"
                function seen(e){
                    if(e.x===e.clientX && e.y===e.clientY && e.deltaZ===0 && e.eventPhase===3 && !e.altKey && !e.metaKey)
                    trace+=" "+e.x+"/"+e.y+":"+e.deltaX+"/"+e.deltaY+"/"+e.deltaMode+":"+e.shiftKey+"/"+e.ctrlKey+"/"+e.defaultPrevented
                }
                function scroll(e){trace+=" S"+e.target.scrollTop}
                if(runtime==="vue")Vue.createApp({methods:{seen,scroll,block(){}}}).mount("main")
                else {
                    const p=document.querySelector("#panel")
                    p.addEventListener("wheel",e=>e.preventDefault(),{once:true})
                    p.parentNode.addEventListener("wheel",seen)
                    p.addEventListener("scroll",scroll)
                }
            }""",runtime)
            page.mouse.move(20,32)
            page.keyboard.down("Control")
            # Chromium divides injected wheel deltas by deviceScaleFactor.
            # The scenario uses CSS pixels, as does the delivered WheelEvent.
            unit=1 if args.native_scale else scale
            page.mouse.wheel(4*unit,60*unit)
            page.keyboard.up("Control")
            page.wait_for_function("trace!=='Log'")
            assert page.evaluate("trace")==checks[0],page.evaluate("trace")
            assert page.locator("#panel").evaluate("e=>e.scrollTop===0 && e.scrollLeft===0")
            page.mouse.wheel(0,28*unit)
            page.wait_for_function("trace.includes(' S')",timeout=3000)
            trace=page.evaluate("trace")
            print(browser.version, runtime, scale, trace)
            (OUT/f"wheel-{runtime}-{scale}-{args.native_scale}.json").write_text(json.dumps(trace))
            if trace!=checks[1]:
                failures.append((runtime,scale,trace,checks[1]))
            page.close()
        browser.close()
assert not failures,failures
