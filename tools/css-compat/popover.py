"""Exercise ordinary manual popovers without a dialog or model binding."""
import json
import argparse
from PIL import Image
from browser_case import chrome, page_for
from pathlib import Path
from native_hosts import NativeHosts

import sys


def prepare(browser, out, options):
    kind = options[options.index("--mode")+1] if "--mode" in options else "manual"
    source="""<template><window width="480px" height="320px">
<div class="stage">
<button type="button" popovertarget="box">Toggle</button>
<button type="button" popovertarget="box" popovertargetaction="show">Show</button>
<button type="button" popovertarget="box" popovertargetaction="hide">Hide</button>
<button type="button">Outside</button>
<section id="box" popover="manual"><button type="button" popovertarget="box" popovertargetaction="hide">Close</button></section>
</div>
</window></template>
<script lang="rust">struct State {count:i32} fn init()->State {State{count:0}} impl State {}</script>
<style>
body {margin:0}
.stage {display:flex;flex-direction:column;align-items:flex-start;width:120px;height:200px;overflow:clip}
button {box-sizing:border-box;width:80px;height:36px}
[popover] {box-sizing:border-box;width:144px;height:96px;background:#206090;border:0;padding:0}
section:popover-open > button {width:112px}
.stage:has(>[popover]:popover-open)>[popovertarget] {width:96px}
</style>"""
    source=source.replace('popover="manual"',f'popover="{kind}"')
    manual=kind=="manual"
    if ("--autofocus" in options):
        source=source.replace('>Close',' autofocus>Close')
    if ("--rust" in options):
        source=source.split("<script")[0]+'<script lang="rust">type State=bool;</script>'+source.split("</script>")[1]
    (out/"App.rv").write_text(source,encoding="utf8")
    def check(opened):
        steps=[{"assertBounds":{"label":"Toggle","width":96 if opened else 80,"tolerance":0}}]
        steps.append({"assertVisible" if opened else "assertHidden":"Close"})
        if opened:
            steps.append({"assertBounds":{"label":"Close","x":168,"y":112,"width":112,"height":36,"tolerance":0}})
        return steps

    def panel_bounds(path):
        image=Image.open(path).convert("RGB")
        mask=Image.new("1",image.size)
        mask.putdata([pixel==(32,96,144) for pixel in (image.get_flattened_data() if hasattr(image,"get_flattened_data") else image.getdata())])
        return mask.getbbox()

    steps=check(False)
    steps.extend([{"key":"Tab"},{"assertFocused":"Toggle"},{"key":"Enter"},*check(True),
                  {"assertFocused":"Close" if ("--autofocus" in options) else "Toggle"},
                  {"screenshot":str(out/"open.png")},{"key":"Escape"},*check(manual),{"click":"Hide"},*check(False)])
    steps.append({"screenshot":str(out/"closed.png")})
    for action,opened in [("Toggle",True),("Show",True),("Escape",manual),("Show",True),("Outside",manual),
                          ("Hide",False),("Hide",False),("Show",True),("Close",False),
                          ("Toggle",True),("Toggle",False)]:
        if action=="Outside":
            steps.extend([{"pointerDown":[40,126]},{"pointerUp":[40,126]}])
        else:
            steps.append({"key":"Escape"} if action=="Escape" else {"click":action})
        steps.extend(check(opened))
        if action=="Close" and not manual:
            steps.append({"assertFocused":"Show"})
        if action=="Close" and manual and ("--blur" in options):
            steps.append({"assertFocused":None})
        if action in ("Outside","Hide") or action=="Toggle" and not opened:
            steps.append({"assertFocused":action})
        if action=="Toggle" and opened:
            steps.append({"assertFocused":"Close" if ("--autofocus" in options) else "Toggle"})
    if not manual:
        # External hide retains the button's own focus. A keyboard close from
        # within the popover restores the opener, including after a prior hide.
        steps.extend([{"click":"Show"}, *check(True), {"click":"Hide"}, *check(False),
                      {"assertFocused":"Hide"}])
        if ("--autofocus" in options):
            steps.extend([{"click":"Toggle"}, *check(True), {"assertFocused":"Close"},
                          {"key":"Enter"}, *check(False), {"assertFocused":"Toggle"}])
    with page_for(browser, 480, 320) as page:
        html=source.split("<window",1)[1].split(">",1)[1].split("</window>")[0]
        page.set_content("<!doctype html><style>"+source.split("<style>")[1]+html)
        for step in steps:
            key,value=next(iter(step.items()))
            if key=="key":
                page.keyboard.press(value)
            elif key=="screenshot":
                path=out/("chrome-"+Path(value).name)
                page.screenshot(path=path)
                assert panel_bounds(path)==((168,112,312,208) if path.stem=="chrome-open" else None)
            elif key in ("pointerDown","pointerUp"):
                page.mouse.move(*value)
                (page.mouse.down if key=="pointerDown" else page.mouse.up)()
            elif key=="click":
                page.get_by_text(value,exact=True).click()
            elif key=="assertBounds":
                box=page.get_by_text(value["label"],exact=True).bounding_box()
                assert box and all(box[k]==v for k,v in value.items() if k in box),(step,box)
            elif key=="assertFocused" and value is None:
                page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))")
                assert page.evaluate("document.activeElement === document.body"),step
            elif key=="assertFocused":
                assert page.evaluate("document.activeElement.textContent.trim()")==value,step
            else:
                assert page.get_by_text(value,exact=True).is_visible()==(key=="assertVisible"),step
        print("Chrome",kind,"popover lifecycle passed")

    def verify(mode):
        for name in ("open.png","closed.png"):
            path=out/name
            path=path.replace(out/(mode+"-"+name))
            assert panel_bounds(path)==panel_bounds(out/("chrome-"+name)),(mode,name,panel_bounds(path))
        print(mode,kind,"popover lifecycle passed")

    return steps, verify


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("cli",type=Path)
    parser.add_argument("--browser",type=Path,required=True)
    parser.add_argument("--ruvis-path",type=Path)
    parser.add_argument("--mode",default="manual",choices=["manual","auto","hint"])
    parser.add_argument("--rust",action="store_true")
    parser.add_argument("--autofocus",action="store_true")
    parser.add_argument("--blur",action="store_true",help="Require element-blur 1 for manual focus clearing")
    args=parser.parse_args()
    out=Path(__file__).resolve().parents[2]/"target/css-popover"
    out.mkdir(parents=True,exist_ok=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        result=hosts.run(args.cli.resolve(),out,mode,*(["--ruvis-path",str(args.ruvis_path.resolve())] if args.ruvis_path else []))
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1800])
        verify(mode)
