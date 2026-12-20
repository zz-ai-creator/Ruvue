"""Verify relation invalidation and fractional media queries in both native hosts."""
import json
import os
from pathlib import Path
import subprocess
import sys

out = Path(__file__).resolve().parents[2] / "target/css-relations"
out.mkdir(exist_ok=True, parents=True)
(out / "App.rv").write_text("""<template>
<window width="400px" height="400px">
  <div class="group wide:layout">
    <input class="controller" type="checkbox" v-model="state" aria-label="Ready"/>
    <button class="near">Near</button>
    <button class="far">Far</button>
    <button class="theme">Theme</button>
    <button class="inherited">Inherited</button>
    <button class="guard">Guard</button>
    <input class="tri" type="checkbox" v-model="state" :indeterminate="state" aria-label="Tri"/>
    <button class="probe">Probe</button>
  </div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.group {display:flex;flex-direction:column;align-items:flex-start;--size:80px;}
button {width:80px;height:36px;}
.wide\\:layout { & > * { &:last-child {height:39px;} } }
.absent\\:layout { & > * { &:last-child {height:71px;} } }
.tri:indeterminate + .probe {width:113px;}
input:checked + .near {width:101px;}
input:checked + .guard {width:120px;}
input:checked ~ .far {width:102px;}
:root {--theme-size:80px;}
:root:has(input.controller[type=checkbox]:checked) {--theme-size:104px;}
.inherited {width:var(--theme-size);}
.group:has(> input:checked) {--size:103px;}
.theme {width:var(--size);}
@media screen and (min-width:399.98px) and (max-width:400.01px) {
  .group:has(input:checked) .theme {height:42px;}
}
</style>""", encoding="utf8")
steps = []
for index in range(3):
    checked = index == 1
    if index:
        steps.append({"click": "Ready"})
    steps.append({"assertBounds":{"label":"Probe","width":113 if checked else 80,"height":39,"tolerance":0}})
    steps.append({"assertBounds":{"label":"Guard","width":80,"tolerance":0}})
    steps.append({"assertSemantics": {"label": "Ready", "checked": checked}})
    for i, label in enumerate(("Near", "Far", "Theme", "Inherited")):
        steps.append({"assertBounds": {"label": label, "width": 101+i if checked else 80,
                                       "height": 42 if checked and i == 2 else 36, "tolerance": 0}})
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
for mode in ("required", "off"):
    run = subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:2200])
    print(mode, "checked, adjacent, subsequent, child, descendant and rollback passed")
