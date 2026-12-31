"""Check dynamic readonly, disabled and editable state on both hosts."""
import json
from pathlib import Path
import sys

from native_hosts import NativeHosts


def prepare(browser, out, options):
    (out / "App.rv").write_text("""<script lang="rust">struct State {locked:bool,inactive:bool,text:String} fn init()->State {State{locked:false,inactive:false,text:"".into()}} impl State {fn lock(&mut self){ self.locked=!self.locked ;} fn disable(&mut self){ self.inactive=!self.inactive ;}}</script>
<template><window width="400px" height="300px">
<input aria-label="Field" v-model="text" :readonly="locked" :disabled="inactive"/>
<button @click="lock()">Lock</button>
<button @click="disable()">Disable</button>
</window></template>
<style>
input,button {box-sizing:border-box;width:120px;height:36px}
:read-only {width:140px}
:read-write {width:160px}
input[readonly] {height:44px}
</style>""", encoding="utf8")


    def state(locked, disabled):
        return [
            {"assertBounds": {"label": "Field", "width": 140 if locked or disabled else 160,
                              "height": 44 if locked else 36, "tolerance": 0}},
            {"assertBounds": {"label": "Lock", "width": 140, "tolerance": 0}},
        ]


    steps = [*state(False, False), {"click": "Lock"}, *state(True, False),
             {"click": "Disable"}, *state(True, True), {"click": "Lock"},
             *state(False, True), {"click": "Disable"}, *state(False, False)]
    return steps


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "target/css-editable"
    out.mkdir(exist_ok=True, parents=True)
    steps = prepare(None, out, sys.argv[1:])
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    hosts = NativeHosts()
    for mode in ("required", "off"):
        result = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[:1300])
        print(mode, "editable states passed")
