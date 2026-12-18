"""Compare CSS cascade and restoration against an independent browser document."""
import argparse
import importlib.util
import json
from pathlib import Path
import subprocess
import time

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "fixtures/cascade"
spec = importlib.util.spec_from_file_location("raster", HERE / "raster-parity.py")
raster = importlib.util.module_from_spec(spec)
spec.loader.exec_module(raster)

HTML = """<!doctype html><style>
* {box-sizing:border-box}body{margin:0}button{display:block;padding:0;border:0}
.item {width:110px}
:where([data-child]).shared {width:var(--size,var(--default,35px))}
</style><link rel="stylesheet" href="global.css">
<link rel="stylesheet" href="overrides.css"><style>
:where([data-app]).shared {width:80px}
.box {width:140px}
.wide.hot {height:120px}
</style><body class="page">
<div id="card" style="height:90px" class="item box">
<div id="inside" class="shared" data-child></div>
<div id="slot" class="shared" data-app></div></div>
<div id="sibling" class="shared" data-app></div>
<button id="toggle" aria-label="Toggle"></button>
<script>
toggle.onclick=()=>{
  const active=card.classList.toggle("hot");
  card.classList.toggle("wide",active);
  card.style.width=active?"200px":"";
  card.style.setProperty("--size",active?"60px":"");
}
</script>"""


def check(browser, out, cli, engine, theme, scale):
    directory = out / f"{engine}-{theme}-{scale}"
    directory.mkdir()
    raster.css.EVIDENCE = directory
    page = browser.new_page(viewport={"width":320,"height":280},
                            device_scale_factor=scale, color_scheme=theme)
    page.goto((out / "index.html").as_uri())
    assert page.get_by_role("button", name="Toggle").count() == 1
    steps, states = [], {}
    for state in ("rest", "hover", "active", "restored"):
        if state == "hover":
            page.mouse.move(20, 132)
            steps.append({"pointerMove":[20,132]})
        if state in ("active", "restored"):
            page.mouse.click(20, 132)
            steps.append({"clickAt":[20,132]})
        raster.css.reference(page, directory / (state + ".png"))
        states[state] = page.evaluate("""() => Object.fromEntries(
            [...document.querySelectorAll("[id]")].map(el=>{
                const {x,y,width,height}=el.getBoundingClientRect();
                return [el.id,{x,y,width,height,background:getComputedStyle(el).backgroundColor}];
            }))""")
        steps.append({"screenshot":str(directory / state / "native.png")})
    page.close()
    scenario = directory / "scenario.json"
    scenario.write_text(json.dumps(steps), encoding="utf8")

    def invoke(cmd, *args):
        proc = subprocess.run([cli,cmd,SOURCE/"App.ruvue","--engine",engine,
                               "--scale",str(scale),"--theme",theme,"--json",*args],
                              capture_output=True,encoding="utf8",timeout=300)
        (directory / (cmd + ".json")).write_text(proc.stdout,encoding="utf8")
        if proc.returncode:
            raise RuntimeError((proc.stdout or proc.stderr)[:900])
        return json.loads(proc.stdout)

    tree = invoke("tree")
    errors = []
    for node in tree["elements"]:
        key = node.get("elementId")
        if key in states["rest"]:
            if node["layoutBounds"] != {k:states["rest"][key][k] for k in ("x","y","width","height")}:
                errors.append(key)
    if {n.get("elementId") for n in tree["elements"] if n.get("elementId")} != set(states["rest"]):
        errors.append("element IDs")
    if not any(n.get("role")=="Button" and n["label"]=="Toggle" for n in tree["elements"]):
        errors.append("button semantics")
    invoke("test","--scenario",scenario)
    frames = {s:raster.compare(directory/s, directory/s/"native.png") for s in states}
    return dict(computed=states, errors=errors, frames=frames)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cli", default="ruvue")
    args = parser.parse_args()
    out = HERE.parent / "target/cascade-parity" / str(time.time_ns())
    out.mkdir(parents=True)
    print(out, flush=True)
    (out/"index.html").write_text(HTML.replace("<style>",f'<base href="{SOURCE.as_uri()}/"><style>',1),encoding="utf8")
    results = {}
    failed = False
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="chrome")
        for engine in ("quickjs","v8"):
            for theme in ("light","dark"):
                for scale in (1,2):
                    key=f"{engine}-{theme}-{scale}"
                    result=results[key]=check(browser,out,args.cli,engine,theme,scale)
                    counts=[max(f["differentPixels"] for f in frames) for frames in result["frames"].values()]
                    print(key,result["errors"],counts,flush=True)
                    failed |= bool(result["errors"] or any(counts))
                    (out/"report.json").write_text(json.dumps(results,indent=2),encoding="utf8")
        browser.close()
    raise SystemExit(int(failed))


if __name__=="__main__":
    main()
