"""Default actions and toggle order on a persistent ordinary element."""
import json
import sys
from pathlib import Path
from native_hosts import NativeHosts

cli, ruvis = (Path(arg).resolve() for arg in sys.argv[1:])
out = Path(__file__).resolve().parents[2]/"target/css-popover-events"
out.mkdir(parents=True,exist_ok=True)
(out/"App.rv").write_text("""<script setup lang="ts">
const message = ref("Log")
function before(){message.value += " B"}
function change(old,current){message.value += " " + old + "-" + current}
function stop(){message.value += " X"}
</script>
<template><window width="480px" height="320px">
<button type="button" popovertarget="p" @click.prevent.once="stop()">Open</button>
<section id="p" popover="auto" @beforetoggle.prevent.once="stop()" @beforetoggle="before()" @toggle="change($event.oldState,$event.newState)">
<button type="button" popovertarget="p" popovertargetaction="hide">Close</button>
</section>
<text>{{ message }}</text>
</window></template>
<style>section {width:160px;height:90px}button {width:90px;height:40px}</style>""",encoding="utf8")
steps = []
for action, visible, trace in [
    ("Open",False,"Log X"),
    ("Open",False,"Log X X B"),
    ("Open",True,"Log X X B B closed-open"),
    ("Close",False,"Log X X B B closed-open B open-closed"),
]:
    steps.extend([{"click":action},{"assertVisible" if visible else "assertHidden":"Close"},{"assertVisible":trace}])
(out/"steps.json").write_text(json.dumps(steps),encoding="utf8")
hosts=NativeHosts()
for mode in ("required","off"):
    result=hosts.run(cli,out,mode,*([] if sys.argv[2] == "crates.io" else ["--ruvis-path",str(ruvis)]))
    if result.returncode:
        raise RuntimeError((result.stdout+result.stderr)[:1600])
    print(mode,"popover cancellation and toggle order passed")
