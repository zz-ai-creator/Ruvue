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
.guard:nth-child(2n+2) { height:40px; }
.guard:nth-last-child(3) { height:41px; }
.guard:nth-of-type(-n+4) { height:99px; }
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
    steps.append({"assertBounds":{"label":"Guard","height":41,"width":80,"tolerance":0}})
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

# Geometry must track keyboard focus entering and leaving the group without
# changing any model values. Verify both direct and inherited dependencies.
(out / "App.rv").write_text("""<template>
<window width="400px" height="400px">
  <div class="box">
    <button class="a">One</button>
    <button class="b">Two</button>
  </div>
  <button class="c">Three</button>
  <div class="empty"></div><button class="d">Four</button>
</window></template>
<style>
window,.box {display:flex;flex-direction:column;align-items:flex-start;}
button {width:70px;height:32px;}
.box:has(>:nth-child(2)) {--two:37px;}
.a {height:var(--two,30px);}
.empty:empty {height:8px;}
.box:has(> .a:focus-visible) .b {width:121px;}
.a:focus + .b {height:41px;}
@media print, screen and (min-width:390px) {
  .c { &:is(:focus-visible,[disabled]) { width:89px; } }
}
@media print { .c {width:100px;} }
.box:has(:focus-visible) {--size:93px;}
.a {width:var(--size,70px);}
</style>""", encoding="utf8")
steps = []
for label in (None, "One", "Two", "Three"):
    if label:
        steps.extend([{"key":"Tab"}, {"assertFocused":label}])
    steps.extend([
        {"assertBounds":{"label":"Three","width":89 if label=="Three" else 70,"tolerance":0}},
        {"assertBounds":{"label":"Two","width":121 if label=="One" else 70,
                         "height":41 if label=="One" else 32,"tolerance":0}},
        {"assertBounds":{"label":"One","height":37,"width":93 if label in ("One","Two") else 70,
                         "tolerance":0}},
    ])
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
for mode in ("required", "off"):
    run = subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:2200])
    print(mode, "focus-visible child, descendant, adjacent and rollback passed")

# The system preference remains independent of an author-specified color-scheme.
(out / "App.rv").write_text("""<template>
<window width="400px" height="200px">
  <div class="container"><button class="theme">Theme</button></div>
</window></template>
<style>
.container {display:flex;align-items:flex-start;color-scheme:light;}
.theme {width:60px;height:36px;}
@media (prefers-color-scheme: light) { .theme {width:111px;} }
@media only screen and (prefers-color-scheme: dark) {
  .theme {width:122px;}
  @media (prefers-color-scheme: light) { .theme {width:155px;} }
}
</style>""", encoding="utf8")
for theme, width in (("light",111),("dark",122)):
    (out / "steps.json").write_text(json.dumps([
        {"assertBounds":{"label":"Theme","width":width,"tolerance":0}}
    ]), encoding="utf8")
    for mode in ("required", "off"):
        run = subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json",
                              "--theme", theme, "--json"], cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode),
                             capture_output=True)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:2200])
        print(mode, theme, "system preference with local color-scheme passed")

# The input changes the filtered ordinal of later siblings. Matching both
# alternatives must not count First twice. A nonmember still occupies a DOM slot.
(out / "App.rv").write_text("""<template>
<window width="400px" height="400px">
  <div class="list" data-kind="items">
    <input class="controller" type="checkbox" aria-label="Include" v-model="state"/>
    <button class="member" data-row="yes">First</button>
    <button class="skip">Skip</button>
    <button class="member">Second</button>
    <button data-row="yes">Third</button>
  </div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.list {display:flex;flex-direction:column;align-items:flex-start;}
button {width:80px;height:36px;}
.skip { [data-kind=items] & {--skip:105px;} }
.controller { &:checked ~ .skip {width:130px;} }
.skip { .controller:checked ~ & {height:42px;} }
.controller { .list:has(> &) {--base:36px;} }
.list:not(:has(.missing)) .member {height:var(--base,30px);}
.list:is(:has(> input:checked), :has(.missing)) .member {height:44px;}
.list:where(:not(:has(> input:checked))) .member {width:80px;}
button:nth-child(2n of input:checked, .member, [data-row]) {width:117px;}
button:nth-last-child(2 of .member, [data-row]) {height:41px!important;}
.member {width:80px;}
.skip:has(+ .member) {width:var(--skip,100px);}
.skip:has(~ [data-row], > .missing) {height:39px;}
.skip:has(+ [data-row]) {height:93px;}
</style>""", encoding="utf8")
steps = []
for index in range(3):
    if index:
        steps.append({"click":"Include"})
    for pos, name in enumerate(("First","Second","Third"), 1):
        even = (pos + index % 2) % 2 == 0
        steps.append({"assertBounds":dict(label=name, width=117 if even else 80,
                                         height=41 if pos==2 else (44 if index==1 and pos==1 else 36),tolerance=0)})
    steps.append({"assertBounds":dict(label="Skip", width=130 if index==1 else 105,height=42 if index==1 else 39,tolerance=0)})
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
for mode in ("required", "off"):
    run = subprocess.run([Path(sys.argv[1]).resolve(), "test", "App.rv", "--scenario", "steps.json", "--json"],
                         cwd=out, env=dict(os.environ, RUVUE_DEV_HOST=mode), capture_output=True)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:2000])
    print(mode, "filtered forward and reverse indices, duplicate alternatives and rollback passed")

# Optional independent browser oracle. Preserve all source nodes and selectors.
if "--browser" in sys.argv:
    from playwright.sync_api import sync_playwright

    source = (out / "App.rv").read_text(encoding="utf8")
    markup = source.split("<template>")[1].split("</template>")[0]
    css = source.split("<style>")[1].split("</style>")[0]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=sys.argv[sys.argv.index("--browser") + 1])
        page = browser.new_page(viewport={"width":400, "height":400})
        page.set_content("<!doctype html><style>" + css + "</style>" + markup)
        for step in steps:
            if "click" in step:
                page.get_by_label(step["click"], exact=True).click()
                continue
            ref = step["assertBounds"]
            box = page.get_by_role("button", name=ref["label"], exact=True).bounding_box()
            assert box and all(box[key] == ref[key] for key in ("width","height")), (ref, box)
        browser.close()
    print("Chrome filtered ordinal and sibling bounds passed")
