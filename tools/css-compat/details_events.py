"""Anonymous details content must not become an event target."""
import json
import sys
from pathlib import Path
from native_hosts import NativeHosts

cli, ruvis = (Path(arg).resolve() for arg in sys.argv[1:])
out = Path(__file__).resolve().parents[2]/"target/css-details-events"
out.mkdir(parents=True,exist_ok=True)
(out/"App.rv").write_text("""<script lang="rust">struct State {log:String} fn init()->State {State{log:"Log".into()}} impl State {fn record(&mut self){self.log += " S";} fn child(&mut self){self.log += " C";}}</script>
<template><window width="320px" height="240px">
<details open @pointerdown.self="record()"><summary>Toggle</summary><button @pointerdown="child()">Child</button></details>
<text>{{ log }}</text></window></template>
<style>body{margin:0}details{width:240px;display:block}
summary{height:32px}details::details-content{display:flex;padding:20px;background:blue}
button{width:80px;height:32px}</style>""",encoding="utf8")
steps = []
for x,y,trace in [(8,42,"Log S"),(40,64,"Log S C")]:
    steps.extend([{"pointerDown":[x,y]},{"pointerUp":[x,y]},{"assertVisible":trace}])
steps.extend([{"click":"Toggle"},{"assertHidden":"Child"},{"click":"Toggle"},
              {"assertVisible":"Child"},{"pointerDown":[8,42]},{"pointerUp":[8,42]},
              {"assertVisible":"Log S C S"}])
(out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
hosts=NativeHosts()
for mode in ("required","off"):
    result=hosts.run(cli,out,mode,*([] if sys.argv[2] == "crates.io" else ["--ruvis-path",str(ruvis)]))
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    print(mode,"details event target and remount passed")
