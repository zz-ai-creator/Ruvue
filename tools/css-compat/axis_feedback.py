"""Check directional chaining and consumable logical boundary deltas on both hosts."""
import json
from pathlib import Path
import sys
from native_hosts import NativeHosts


def prepare(browser, out, options):
    (out / "App.rv").write_text("""<template><window width="300px" height="200px">
<div class="outer" role="group" aria-label="Outer">
 <div class="inner" role="group" aria-label="Inner"><div class="large"/></div>
 <div class="large"/>
</div></window></template>
<style>
.outer,.inner {overflow:auto;display:block;width:180px;height:120px}
.inner {width:100px;height:80px;overscroll-behavior:none contain}
.inner:hover {overscroll-behavior:contain none;overscroll-behavior-x:auto}
.large {width:300px;height:300px}
</style>""", encoding="utf8")

    def sample(label, x, y):
        return {"assertScrollBoundary":{"label":label,"delta":[x,y]}}

    wheel = {"wheel":{"at":[30,30],"deltaX":-7,"deltaY":-11}}
    if "--rust" in options:
        with (out / "App.rv").open("a", encoding="utf8") as app:
            app.write('<script lang="rust">#[derive(Default)] struct State {}</script>')
    steps = [
        {"pointerMove":[200,160]},wheel,
        sample("Inner",0,-11),sample("Outer",0,0),sample("Inner",0,0),sample("Outer",0,0),
        {"pointerMove":[30,30]},wheel,wheel,
        sample("Inner",-14,0),sample("Outer",-14,0),sample("Inner",0,0),sample("Outer",0,0),
        {"pointerMove":[200,160]},wheel,sample("Inner",0,-11),sample("Outer",0,0)
    ]
    return steps


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "target/css-axis-feedback"
    out.mkdir(parents=True, exist_ok=True)
    steps = prepare(None, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps))
    hosts = NativeHosts()
    for mode in ("required","off"):
        result=hosts.run(Path(sys.argv[1]).resolve(),out,mode)
        if result.returncode:
            raise RuntimeError((result.stdout+result.stderr)[:1200])
