"""Test relative overlay pseudo-classes on mounted panels and their descendants."""
import json
from pathlib import Path
import sys

from native_hosts import NativeHosts


def prepare(browser, out, options):
    (out / "App.rv").write_text("""<script lang="rust">struct State {shown:bool,modal:bool} fn init()->State {State{shown:false,modal:false}} impl State {fn reveal(&mut self){ self.shown=true ;} fn showDialog(&mut self){ self.modal=true ;}}</script>
<template><window width="400px" height="300px">
<div class="stack">
<button @click="reveal()">Trigger</button>
<dialog popover="auto" v-model="shown" width="180px" height="100px">
<button>Popup</button></dialog>
<button @click="showDialog()">Launch</button>
<dialog v-model="modal" width="180px" height="100px">
<button>Modal</button></dialog>
</div>
</window></template>
<style>
.stack { display:flex;flex-direction:column }
button {box-sizing:border-box;width:80px;height:32px}
.stack:has(>dialog:nth-child(1 of [popover]):popover-open) > button {height:40px}
.stack:has(dialog:nth-last-child(1 of :is(dialog,button):not([popover])):modal) > button {height:44px}
button:has(+[popover]:popover-open) {width:96px}
button:has(+dialog:modal) {width:104px}
dialog[popover]:popover-open > button {width:130px}
dialog:modal:open > button {width:150px}
button:popover-open,button:modal {width:170px}
</style>""", encoding="utf8")
    steps = []
    for label, target, width in [("Trigger", "Popup", 130), ("Launch", "Modal", 150)] * 2:
        steps.extend([{"assertBounds": dict(label=label, width=80, height=32, tolerance=0)},
                      {"click": label},
                      {"assertBounds": dict(label=target, width=width, height=32, tolerance=0)},
                      {"assertBounds": dict(label=label, width=96 if label == "Trigger" else 104,
                                            height=40 if label == "Trigger" else 44, tolerance=0)},
                      {"key": "Escape"}])
    return steps


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "target/css-overlay-relations"
    out.mkdir(exist_ok=True, parents=True)
    steps = prepare(None, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        result = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1300])
        print(mode, "overlay state and reopening passed")
