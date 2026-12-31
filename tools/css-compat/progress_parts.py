"""Exercise CSS progress parts without a framework, including live range changes."""
import argparse
import sys
import json
from pathlib import Path

from native_hosts import NativeHosts
from visual_policy import reference_rgb
from PIL import Image, ImageChops
from browser_case import chrome, page_for


def prepare(browser, out, options):
    markup = """<div class="stage">
<progress aria-label="Load" :value="amount" :max="limit"></progress>
<progress aria-label="Waiting"></progress>
<progress aria-label="Overflow" value="9" max="4"></progress>
<button @click="advance()">Advance</button>
<button @click="resize()">Resize</button>
<input type="checkbox" v-model="native" aria-label="Native"/>
</div>"""
    css = """
body {margin:0}
/* Keep auxiliary controls on the same face and integral size in every
   host. They remain part of the full-frame IR/generated comparison. */
.stage button {font-family:Calibri;font-size:14px}
.stage {display:flex;flex-direction:column;gap:8px;align-items:flex-start}
progress {appearance:none;width:160px;height:16px;color:#2359bc;background:#ff0000;border:0}
progress::-webkit-progress-bar {background:#f5c464}
progress::-webkit-progress-value {background-color:currentColor;width:13px;height:3px}
progress[value="9"]::-webkit-progress-value {background-color:#802248}
.stage:has(:checked) progress[value="9"] {appearance:none}
.stage:has(:checked) progress[value="9"]::-webkit-progress-value {width:20%!important}
progress:indeterminate::-webkit-progress-bar {background-color:#009966}
.stage:has(:checked) progress {appearance:auto}
"""
    script = """<script lang="rust">
#[derive(Default)]
struct State { amount:i32, limit:i32, native:bool }
impl State {
    fn advance(&mut self){self.amount+=1;}
    fn resize(&mut self){self.limit=4;}
}
</script>"""
    if ("--script" in options):
        script = """<script lang="rust">struct State {native:bool,amount:i32,limit:i32} fn init()->State {State{native:false,amount:0,limit:0}} impl State {fn advance(&mut self){self.amount+=1;} fn resize(&mut self){self.limit=4;}}</script>"""
    native_css = css.replace("::-webkit-progress-value", "::-moz-progress-bar" if ("--moz" in options) else "::-ms-fill") if ("--moz" in options) or ("--ms" in options) else css
    (out/"App.rv").write_text('<template><window width="320px" height="240px">'+markup+
                             '</window></template>'+script+'<style>'+native_css+'</style>',encoding="utf8")
    steps = []
    states = [("", 0, 1), ("Advance", 1, 1), ("Resize", 1, 4), ("Advance", 2, 4),
              ("Native", 2, 4), ("Native", 2, 4)]
    with page_for(browser, 320, 240) as page:
        page.set_content("<!doctype html><style>"+css+"</style>"+markup.replace(':value="amount" :max="limit"','value="0" max="1"'))
        for i,(action,amount,limit) in enumerate(states):
            if action:
                steps.append({"click":action})
            if action=="Native":
                page.get_by_label("Native").click()
            page.locator("progress").first.evaluate("(p,x)=>{p.max=x[1];p.value=x[0]}", [amount,limit])
            page.screenshot(path=out/f"chrome-{i}.png", animations="disabled")
            steps.append({"screenshot":str(out/f"step-{i}.png")})

    def verify(mode):
        for i,(_,amount,limit) in enumerate(states):
            rect=(0,0,160,64)
            image=Image.open(out/f"step-{i}.png").convert("RGB").crop(rect)
            image.save(out/f"{mode}-{i}.png")
            if i==4:
                assert not any(color==(35,89,188) for _,color in image.getcolors(160*64))
                bottom=(0,48,160,64)
                chrome=reference_rgb(out/f"chrome-{i}.png").crop(bottom)
                assert ImageChops.difference(chrome,image.crop(bottom)).getbbox() is None
                assert sum(n for n,c in chrome.getcolors(2560) if c==(128,34,72))==32*16
                continue
            expected=reference_rgb(out/f"chrome-{i}.png").crop(rect)
            delta=ImageChops.difference(expected,image)
            print(mode,i,delta.getbbox())
            assert delta.getbbox() is None
            assert sum(n for n,c in image.crop((0,0,160,16)).getcolors(2560) if c==(35,89,188))==160*16*amount//limit

    return steps, verify


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--script", action="store_true")
    alias = parser.add_mutually_exclusive_group()
    alias.add_argument("--ms", action="store_true", help="Compare the MS fill alias with the equivalent WebKit selector in Chrome")
    alias.add_argument("--moz", action="store_true", help="Compare the native Gecko alias with Chrome鈥檚 equivalent fill selector")
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / ("target/css-progress-parts" + ("-script" if args.script else "") + ("-moz" if args.moz else "-ms" if args.ms else ""))
    out.mkdir(parents=True, exist_ok=True)
    with chrome(args.browser) as browser:
        steps, verify = prepare(browser, out, sys.argv[1:])
    (out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
    hosts=NativeHosts()
    for mode in ("required","off"):
        for i in range(6):
            (out/f"step-{i}.png").unlink(missing_ok=True)
        result=hosts.run(args.cli.resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1500])
        verify(mode)
