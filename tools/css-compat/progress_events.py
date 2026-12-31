"""Anonymous progress track and fill must not become an event target."""
import json
import sys
from pathlib import Path
from native_hosts import NativeHosts

cli, ruvis = (Path(arg).resolve() for arg in sys.argv[1:])
out = Path(__file__).resolve().parents[2]/"target/css-progress-events"
out.mkdir(parents=True,exist_ok=True)
(out/"App.rv").write_text("""<script lang="rust">struct State {log:String} fn init()->State {State{log:"Log".into()}} impl State {fn record(&mut self){self.log += " S";}}</script>
<template><window width="320px" height="240px">
<progress aria-label="Load" value="0.5" @pointerdown.self="record()"></progress>
<text>{{ log }}</text></window></template>
<style>body{margin:0}progress{appearance:none;width:160px;height:32px}
progress::-webkit-progress-bar{background:blue}
progress::-webkit-progress-value{background:green}</style>""",encoding="utf8")
steps = []
for x,trace in [(40,"Log S"),(120,"Log S S")]:
    steps.extend([{"pointerDown":[x,16]},{"pointerUp":[x,16]},{"assertVisible":trace}])
(out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
hosts=NativeHosts()
for mode in ("required","off"):
    result=hosts.run(cli,out,mode,*([] if sys.argv[2] == "crates.io" else ["--ruvis-path",str(ruvis)]))
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    print(mode,"progress fill and track targets passed")
