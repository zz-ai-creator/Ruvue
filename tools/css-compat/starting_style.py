"""Check entry, steady update, display:none and re-entry with controlled clocks."""
import argparse
import json
from pathlib import Path
from native_hosts import NativeHosts
from PIL import Image, ImageChops
from browser_case import chrome, page_for

import sys

def prepare(browser, out, options):
    translate = "--translate" in options
    scale = translate or "--scale" in options
    ancestor = "--ancestor" in options
    css = """
body {margin:0;background:white}
.row {display:flex;width:240px;height:60px}
.box {width:60px;height:60px;background:black;transition:opacity 1s linear}
.first {opacity:1;@starting-style {opacity:0}}
@starting-style {.second {opacity:0} .overridden {opacity:0}}
.overridden {opacity:1}
@starting-style {.inactive {opacity:0}}
.inactive {transition:none}
"""
    if scale:
        css+="""
    .second {transition:opacity 1s linear,scale 1s linear;scale:1}
    @starting-style {.second {scale:.6}}
    """
    if translate:
        css += """
    .second {transition:opacity 1s linear,scale 1s linear,translate 750ms linear 250ms;translate:0px}
    @starting-style {.second {translate:-15%}}
    """
    markup = """<div class="row"><div class="box first"></div><div class="box second"></div><div class="box overridden"></div><div class="box inactive"></div></div>"""
    if ancestor:
        markup='<div class="outer">'+markup+'</div>'
        native=markup.replace('<div class="outer"','<div v-show="shown" class="outer"')
    else:
        native=markup.replace('<div class="box','<div v-show="shown" class="box')
    source = """<script lang="rust">struct State {shown:bool,count:i32} fn init()->State {State{shown:true,count:0}} impl State {fn toggle(&mut self){self.shown=!self.shown;} fn update(&mut self){self.count+=1;}}</script>
<template><window width="240px" height="180px">""" + native + """
<button @click="toggle()">Toggle</button><button @click="update()">Update {{ count }}</button></window></template><style>""" + css + "</style>"
    (out/"App.rv").write_text(source,encoding="utf8")

    def colors(path):
        image=Image.open(path).convert("RGB")
        return [image.getpixel((x,30)) for x in (30,90,150,210)]

    steps=[]
    references=[]
    with page_for(browser, 240, 180) as page:
        page.set_content("<!doctype html><style>"+css+"</style>")
        for cycle in range(3):
            if cycle:
                steps.extend([{"click":"Toggle"},{"advanceMs":50},{"click":"Toggle"}])
            page.evaluate("""async ([cycle,markup,ancestor])=>{
            if(cycle) {
                const boxes=document.querySelectorAll(ancestor?'.outer':'.box');
                for(const el of boxes)el.style.display='none';
                document.body.offsetHeight;
                for(const el of boxes)el.style.display='';
            } else document.body.innerHTML=markup;
            window.anim=document.getAnimations();
            for(const a of anim){a.pause();a.currentTime=0}
            await Promise.all(anim.map(a=>a.ready))
        }""",[cycle,markup,ancestor])
            assert page.evaluate("anim.length")==2+int(scale)+int(translate)
            for time in ([0,500] if cycle == 1 else [0,500,1000]):
                if time:
                    steps.append({"advanceMs":500})
                if cycle==0 and time==500:
                    steps.append({"click":"Update 0"})
                page.evaluate("""async time=>{for(const a of anim)a.currentTime=time;
                await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
                if(!anim.every(a=>a.currentTime===time)) throw Error('Unstable animation clock')}""",time)
                if translate and time == 500:
                    # 250ms elapsed of a 750ms translation from -15% to zero.
                    rect = page.locator(".second").bounding_box()
                    assert abs(rect["x"] - 60) < 0.001 and abs(rect["width"] - 48) < 0.001, rect
                print("opacity",cycle,time,page.evaluate("anim.map(a=>[a.currentTime,getComputedStyle(a.effect.target).opacity])"))
                path=out/f"chrome-{len(references)}.png"
                page.screenshot(path=path)
                reference=colors(path)
                assert reference[0]==reference[1] and reference[2:]==[(0,0,0)]*2
                steps.append({"screenshot":str(out/f"frame-{len(references)}.png")})
                references.append(reference)
    print("Chrome",references)
    assert references[:3] == references[5:] and references[:2] == references[3:5]

    def verify(mode):
        observed=[colors((out/f"frame-{i}.png").replace(out/f"{mode}-{i}.png")) for i in range(len(references))]
        print(mode,observed)
        assert observed==references, mode
        for i in range(len(references)):
            def panel(name):
                return Image.open(out/f"{name}-{i}.png").convert("RGB").crop((0,0,240,60))
            delta=ImageChops.difference(panel("chrome"),panel(mode))
            assert not delta.getbbox(),(mode,i,delta.getbbox(),delta.getextrema())
        print(mode,"eight RGB panels matched")

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--ruvis-path", type=Path)
    parser.add_argument("--scale",action="store_true")
    parser.add_argument("--ancestor",action="store_true")
    parser.add_argument("--translate", action="store_true", help="Combine scale with a delayed relative translation")
    args = parser.parse_args()
    if args.translate:
        args.scale = True
    out = Path(__file__).resolve().parents[2] / ("target/css-entry-scale" if args.scale else "target/css-entry-tracks" if args.ruvis_path else "target/css-entry")
    if args.scale and args.ruvis_path:
        out = out.with_name(out.name + "-tracks")
    if args.ancestor:
        out=out.with_name(out.name+"-ancestor")
    if args.translate:
        out = out.with_name(out.name + "-translate")
    out.mkdir(exist_ok=True, parents=True)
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
            raise RuntimeError((result.stdout+result.stderr)[:2400])
        verify(mode)
