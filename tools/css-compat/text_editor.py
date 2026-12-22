"""Independent CSS text probes. Record the compiler result for each declaration."""
import argparse
import json
from pathlib import Path
import subprocess

PROBES = {
    "control": ("span", "color:#165577;font-weight:700;text-decoration:underline"),
    "family": ("span", "font-family:Consolas,monospace"),
    "axes": ("span", 'font-variation-settings:"wght" 620'),
    "decoration": ("span", "text-decoration-line:overline line-through"),
    "background": ("span", "background-color:#ffc400"),
    "rtl": ("rtl","direction:rtl"),
    "isolate": ("span", "unicode-bidi:isolate;direction:rtl"),
    "word": ("p", "word-spacing:6px"),
    "break": ("p", "word-break:break-all"),
    "wrap": ("p", "overflow-wrap:anywhere"),
    "strict": ("p", "line-break:strict"),
    "editor": ("input", "user-select:none"),
    "multi": ("textarea", "user-select:text"),
}


def fixture(tag, css):
    if tag == "rtl":
        body = '<div class="probe" style="display:block;width:120px"><div style="display:inline-block;width:24px;height:24px;background:red"/><div style="display:inline-block;width:32px;height:24px;background:blue"/></div>'
    elif tag == "span":
        body = '<p>Left <span>{{ state }}</span><span class="probe">ABC 123</span> right</p>'
    elif tag == "p":
        body = '<p class="probe">one two abcdefghijklmnopqrstuvwxyz0123456789</p>'
    else:
        body = f'<{tag} aria-label="Entry" class="probe" v-model="state"/>'
    return f"""<template><window width="320px" height="160px">{body}</window></template>
<script lang="rust">type State=String;</script>
<style scoped>p {{ width:160px;font-size:18px }} .probe {{ {css} }}</style>
"""


from native_hosts import NativeHosts
def exercise(cli,out,modern):
    out.mkdir(parents=True,exist_ok=True)
    axes='font-variation-settings:"wght" 620;letter-spacing:4px;' if modern else ""
    selection="input {user-select:none} window:has(:checked) input {user-select:text}" if modern else ""
    markup="""<template>
<window width="360px" height="320px" lang="en">
<p>Left <span class="probe">ABC 123</span> right</p>
<p class="wrap">one two abcdefghijklmnopqrstuvwxyz0123456789</p>
<div class="row"><div class="one"/><div class="two"/></div>
<input aria-label="Entry" v-model="state.entry"/>
<input type="checkbox" aria-label="Switch" v-model="state.active"/>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State {entry:String,active:bool}
</script>
<style scoped>
window { display:flex;flex-direction:column;background:white }
p { font-size:18px;width:320px }
.probe {font-family:Consolas,monospace;background-color:#ffc400;
text-decoration-line:overline line-through;AXES}
.wrap {width:140px;word-spacing:6px;word-break:break-all;overflow-wrap:anywhere;line-break:strict}
.row {display:block;width:120px;height:36px;direction:rtl}
.one,.two {display:inline-block;width:24px;height:24px;background:#ff0000}
.two {width:32px;background:#0000ff}
SELECTION
</style>""".replace("AXES",axes).replace("SELECTION",selection)
    (out/"App.rv").write_text(markup,encoding="utf-8")
    actions=[{"screenshot":"first.png"},{"focus":"Entry"},{"type":"abc"},{"key":"End"},
             {"key":"Shift+ArrowLeft"},{"assertSelection":{"label":"Entry","text":"" if modern else "c"}},
             {"click":"Switch"},{"focus":"Entry"},{"key":"End"},{"key":"Shift+ArrowLeft"},
             {"assertSelection":{"label":"Entry","text":"c"}},{"screenshot":"selected.png"}]
    (out/"steps.json").write_text(json.dumps(actions))
    hosts=NativeHosts()
    from PIL import Image,ImageChops
    frames = ("first", "selected")
    for mode in ["required","off"]:
        for key in frames:
            (out / f"{key}.png").unlink(missing_ok=True)
        result=hosts.run(cli.resolve(),out,mode)
        if result.returncode:
            print(result.stdout.decode(errors="replace")[:1400])
            raise RuntimeError(result.stderr[:400])
        for key in frames:
            pic=Image.open(out/(key+".png")).convert("RGB")
            assert pic.size == (360, 320), (mode, key, pic.size)
            pic.save(out/(key+"-"+mode+".png"))
            if mode=="off":
                assert not ImageChops.difference(pic,Image.open(out/(key+"-required.png"))).getbbox()
    initial=Image.open(out/"first-required.png").convert("RGB")
    def columns(color):
        pixels=[x for y in range(initial.height) for x in range(initial.width)
                if initial.getpixel((x,y))==color]
        return min(pixels),max(pixels),len(pixels)
    blue=columns((0,0,255))
    red=columns((255,0,0))
    assert blue[2]==32*24 and red[2]==24*24
    if modern:
        assert blue[1]+1==red[0]
    assert columns((255,196,0))[2]>0
    print("identical",blue,red)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("cli",type=Path)
    p.add_argument("out",type=Path)
    p.add_argument("--exercise",action="store_true")
    p.add_argument("--modern",action="store_true")
    a=p.parse_args()
    if a.exercise:
        return exercise(a.cli,a.out,a.modern)
    a.out.mkdir(parents=True,exist_ok=True)
    results={}
    for name,(tag,css) in PROBES.items():
        src=a.out/(name+".rv")
        src.write_text(fixture(tag,css),encoding="utf-8")
        proc=subprocess.run([a.cli,"check",src,"--json"],capture_output=True)
        data=json.loads(proc.stdout)
        results[name]=[data["ok"],[d["message"] for d in data.get("diagnostics",[])]]
        print(name,results[name])
        rejected={"isolate"} if a.modern else {"axes","editor","multi","isolate"}
        assert data["ok"]==(name not in rejected) and (proc.returncode==0)==data["ok"]
        if not data["ok"]:
            assert data["diagnostics"][0]["code"]=="RV9001"
    (a.out/"results.json").write_text(json.dumps(results,indent=2))


if __name__=="__main__":
    main()
