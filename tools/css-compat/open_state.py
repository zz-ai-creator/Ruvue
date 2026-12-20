"""Verify :open from native control state, independent of ARIA on ordinary buttons."""
import json
from pathlib import Path
import sys

from native_hosts import NativeHosts

out = Path(__file__).resolve().parents[2] / "target/css-open"
out.mkdir(exist_ok=True, parents=True)
(out / "App.rv").write_text("""<template><window width="400px" height="300px">
<select aria-label="Mode" v-model="mode"><option value="">First</option><option value="b">Second</option></select>
<button aria-expanded="true">Independent</button>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State { mode: String }
</script>
<style>
select,button {box-sizing:border-box;width:128px;height:36px;}
select { &:open {width:172px} }
button:open {width:190px}
</style>""", encoding="utf8")


def state(opened):
    return [
        {"assertSemantics": {"label": "Mode", "role": "Select", "expanded": opened}},
        {"assertBounds": {"label": "Mode", "width": 172 if opened else 128, "height": 36, "tolerance": 0}},
        {"assertBounds": {"label": "Independent", "width": 128, "height": 36, "tolerance": 0}},
    ]


steps = [*state(False), {"key": "Tab"}, {"key": "Enter"}, *state(True),
         {"key": "Escape"}, *state(False), {"click": "Mode"}, *state(True),
         {"click": "Second"}, *state(False)]
for key, value in (("Home", "First"), ("ArrowDown", "Second"), ("ArrowUp", "First"), ("End", "Second")):
    steps.extend([{"key": key}, {"assertSemantics": {"label": "Mode", "role": "Select", "value": value}}, *state(False)])
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required", "off"):
    result = hosts.run(Path(sys.argv[1]).resolve(), out, mode)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[:1600])
    print(mode, "select open and rollback passed")
