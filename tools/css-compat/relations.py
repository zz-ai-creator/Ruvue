"""Verify relation invalidation and fractional media queries in both native hosts."""
import json
import hashlib
from pathlib import Path
from native_hosts import NativeHosts, rust_fixture
import os
import sys

from browser_case import chrome, page_for


def compare_browser(browser, source, steps, conditional=False, class_binding=False, viewport_width=400, sheet=b'', shared_checks=False, aria_binding=False):
    markup = source.split("<template>")[1].split("</template>")[0]
    css = sheet.decode() + source.split("<style>")[1].split("</style>")[0]
    with page_for(browser, viewport_width, 400) as page:
        page.set_content("<!doctype html><style>" + css + "</style>" + markup)
        if aria_binding:
            page.evaluate("""() => {
                const control = document.querySelector("input")
                const sync = () => document.querySelector(".field").setAttribute("aria-invalid", String(control.checked))
                control.addEventListener("change", sync)
                sync()
            }""")
        if shared_checks:
            page.evaluate("""() => {
                const [source, mirror] = document.querySelectorAll('input')
                source.addEventListener('change', () => { mirror.checked = source.checked })
            }""")
        if class_binding:
            page.evaluate("""() => {
                const toggle = document.querySelector('input')
                toggle.addEventListener('change', () =>
                    document.querySelector('.item').classList.toggle('muted', toggle.checked))
            }""")
        if conditional:
            # Reproduce v-if by mounting the same element at its original
            # position. The browser receives no additional CSS.
            page.evaluate("""() => {
                const spacer = document.querySelector('[v-if]');
                const slot = document.createComment('v-if');
                spacer.replaceWith(slot);
                document.querySelector('input').addEventListener('change', event => {
                    if (event.target.checked) slot.after(spacer);
                    else spacer.remove();
                });
            }""")
        for step in steps:
            if "pointerMove" in step:
                page.mouse.move(*step["pointerMove"])
                continue
            if "pointerDown" in step or "pointerUp" in step:
                down = "pointerDown" in step
                page.mouse.move(*step["pointerDown" if down else "pointerUp"])
                (page.mouse.down if down else page.mouse.up)()
                continue
            if "type" in step:
                page.keyboard.type(step["type"])
                continue
            if "key" in step:
                page.keyboard.press(step["key"])
                continue
            if "click" in step:
                page.get_by_label(step["click"], exact=True).click()
                continue
            ref = step["assertBounds"]
            box = page.get_by_role("button", name=ref["label"], exact=True)
            if not box.count():
                box = page.get_by_label(ref["label"], exact=True)
            box = box.bounding_box()
            assert box and all(box[key] == ref[key] for key in ("width","height")), (ref, box)


def modal_sheet():
    modal_sheet = (Path(__file__).resolve().parent / "node_modules/daisyui/components/modal.css").read_bytes()
    assert hashlib.sha256(modal_sheet).hexdigest() == "d8a95a7092cdc44da009884a87641e323ed317d177a454a0d22defdc5beed135"
    return modal_sheet


def fixtures(direct_focus=False):
    source = """<template>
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
</style>"""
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
    yield "checked", source, steps, None, None, "checked, adjacent, subsequent, child, descendant and rollback passed"

    # Geometry must track keyboard focus entering and leaving the group without
    # changing any model values. Verify both direct and inherited dependencies.
    source = """<template>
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
</style>"""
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
    yield "focus", source, steps, None, None, "focus-visible child, descendant, adjacent and rollback passed"
    # Only the independent fixture uses this legacy spelling. Browser CSS stays standard.
    original = source
    source = source.replace(":focus-visible", ":-MoZ-FocusRing")
    yield "focus-alias", source, steps, None, None, "focusring alias, relative selector and rollback passed"
    source = original
    # The system preference remains independent of an author-specified color-scheme.
    source = """<template>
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
</style>"""
    for theme, width in (("light",111),("dark",122)):
        yield f"theme-{theme}", source, [{"assertBounds":dict(label="Theme",width=width,tolerance=0)}], theme, None, f"{theme} preference with local color-scheme passed"

    # The input changes the filtered ordinal of later siblings. Matching both
    # alternatives must not count First twice. A nonmember still occupies a DOM slot.
    source = """<template>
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
</style>"""
    steps = []
    for index in range(3):
        if index:
            steps.append({"click":"Include"})
        for pos, name in enumerate(("First","Second","Third"), 1):
            even = (pos + index % 2) % 2 == 0
            steps.append({"assertBounds":dict(label=name, width=117 if even else 80,
                                             height=41 if pos==2 else (44 if index==1 and pos==1 else 36),tolerance=0)})
        steps.append({"assertBounds":dict(label="Skip", width=130 if index==1 else 105,height=42 if index==1 else 39,tolerance=0)})
    yield "filtered", source, steps, None, {}, "filtered forward and reverse indices, duplicate alternatives and rollback passed"


    # Rank in the complete sibling set, then apply the subject condition. A
    # conditional sibling changes child ranks but leaves button type ranks intact.
    source = """<template>
<window width="400px" height="360px">
  <input type="checkbox" aria-label="Insert" v-model="state"/>
  <div class="outer"><div class="row">
    <div class="spacer" v-if="state"></div>
    <button class="start">Start</button>
    <button class="end">End</button>
  </div></div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.outer,.row {display:flex;flex-direction:column;align-items:flex-start;}
button {width:80px;height:30px;}
.row {
  &:has(> .start:first-child) > .start {width:99px;}
  &:has(> .start:nth-child(2)) > .start {width:122px;}
  &:has(> button.end:nth-last-child(1)) > .end {width:111px;}
  &:has(> .end:nth-of-type(2)) > .end {height:42px;}
  &:has(> .start:only-of-type) > .start {height:90px;}
}
.outer:has(.start:nth-last-of-type(2)) .start {height:38px;}
.outer:has(> .start:first-child) .start {height:92px;}
</style>"""
    steps = []
    for index in range(3):
        if index:
            steps.append({"click":"Insert"})
        steps.append({"assertBounds":dict(label="Start", width=122 if index==1 else 99,
                                         height=38,tolerance=0)})
        steps.append({"assertBounds":dict(label="End", width=111,height=42,tolerance=0)})
    yield "conditional", source, steps, None, dict(conditional=True), "child and descendant subjects, type ranks and conditional projection passed"


    # The inner path shares its first ancestor with the outer selector. Child
    # edges must expire, and :where must not add the specificity of its path.
    source = """<template>
<window width="400px" height="360px">
  <div class="tree">
    <input type="checkbox" aria-label="Toggle" v-model="state"/>
    <div class="branch"><button class="item">Direct</button>
      <div class="wrap"><button class="item">Deep</button></div>
    </div>
    <button class="item">Outside</button>
  </div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.tree,.branch,.wrap {display:flex;flex-direction:column;align-items:flex-start;}
.item {width:80px;height:30px;}
.tree :where(.tree > .branch > .item) {width:102px;}
.tree :is(.tree:has(> input:checked) .branch > .item) {width:132px;}
.tree button:not(.branch > .item) {height:37px;}
.tree .item {min-width:75px;}
.tree :where(.tree .branch .item) {min-width:180px;}
.tree .item:is(.branch .wrap > button) {width:111px;}
</style>"""
    steps = []
    for index in range(3):
        if index:
            steps.append({"click":"Toggle"})
        for name, width, height in (("Direct",132 if index==1 else 102,30),
                                    ("Deep",111,37),("Outside",80,37)):
            steps.append({"assertBounds":dict(label=name,width=width,height=height,tolerance=0)})
    yield "logical", source, steps, None, {}, "logical ancestor overlap, specificity and invalidation passed"

    # Check both orders of physical/logical cascade, min/max constraints and
    # resetting the maximum after live invalidation.
    source = """<template>
<window width="400px" height="360px">
  <div class="stack">
    <input type="checkbox" aria-label="Toggle" v-model="state"/>
    <button class="axis">Axis</button>
    <button class="limits">Limits</button>
  </div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.stack {display:flex;flex-direction:column;align-items:flex-start;}
.axis {width:86px;inline-size:112px;block-size:56px;height:35px;}
.limits {inline-size:130px;block-size:40px;max-inline-size:94px;min-block-size:47px;}
@supports (inline-size: 1rem) and (max-block-size: none) {
  .stack:has(input:checked) .limits {max-inline-size:none;min-block-size:0px;}
}
@supports not (block-size: 1deg) {
  .stack:has(input:checked) .axis {min-inline-size:132px;max-block-size:30px;}
}
</style>"""
    steps = []
    for index in range(3):
        if index:
            steps.append({"click": "Toggle"})
        for label, normal, selected in (("Axis", (112, 35), (132, 30)), ("Limits", (94, 47), (130, 40))):
            width, height = selected if index == 1 else normal
            steps.append({"assertBounds": dict(label=label, width=width, height=height, tolerance=0)})
    yield "sizing", source, steps, None, {}, "logical sizing, physical cascade, feature conditions and rollback passed"

    # A logical alternative and its surrounding state must hold on one node.
    # The second checkbox is deliberately wrapped and cannot satisfy a child query.
    source = """<template>
<window width="400px" height="360px">
  <div class="panel">
    <input type="checkbox" aria-label="Direct" v-model="state.direct"/>
    <div><input type="checkbox" aria-label="Nested" v-model="state.nested"/></div>
    <button class="probe">Probe</button>
  </div>
</window></template>
<script lang="rust">#[derive(Default)] struct State { direct:bool, nested:bool }</script>
<style>
.panel {display:flex;flex-direction:column;align-items:flex-start;}
.probe {width:80px;height:32px;}
.panel {
  &:not(.closed):has(> :is([type=radio],[type=checkbox]):focus-visible) .probe {width:136px;}
  &:not(.panel):has(> input:checked) .probe {width:182px;}
}
.panel:has(> :first-child:where(input,.absent):checked) .probe {height:63px;}
.panel:has(> :last-child:is(input,.absent)) .probe {width:180px;}
.panel > .probe:nth-child(2 of :is(input:checked,.missing),button) {max-height:56px;}
.panel:has(> :where(.panel,input)) .probe {min-width:156px;}
.panel .probe {min-width:76px;}
</style>"""
    steps = []
    for key, width, height in [(None, 80, 32), ("Tab", 136, 32), ("Space", 136, 56),
                               ("Space", 136, 32), ("Tab", 80, 32), ("Space", 80, 32),
                               ("Tab", 80, 32)]:
        if key:
            steps.append({"key": key})
        steps.append({"assertBounds": dict(label="Probe", width=width, height=height, tolerance=0)})
    yield "alternatives", source, steps, None, {}, "logical child alternatives, focus, specificity and rank passed"

    # The condition belongs to the editor, not to the placeholder pseudo-element.
    # Empty text without a placeholder must not affect the group.
    source = """<template>
<window width="400px" height="400px">
  <div class="fields">
    <input class="first" aria-label="First" placeholder="First hint" v-model="state.first"/>
    <button class="probe">Probe</button>
    <textarea aria-label="Notes" placeholder="Second hint" v-model="state.second"></textarea>
    <input aria-label="No hint" v-model="state.other"/>
    <button disabled>Locked</button>
  </div>
</window></template>
<script lang="rust">#[derive(Default)] struct State { first:String, second:String, other:String }</script>
<style>
.fields {display:flex;flex-direction:column;align-items:flex-start;}
.first {width:140px;height:40px;box-sizing:border-box;}
.first:placeholder-shown {width:170px;}
.probe {width:80px;height:32px;}
.first:placeholder-shown + .probe {width:115px;}
.fields:has(input[disabled]) .probe {min-width:180px;}
.fields:not(:has(> button[disabled])) .probe {min-height:78px;}
.fields:has(> textarea:placeholder-shown) .probe {height:46px;}
.fields:not(:has(input:placeholder-shown, textarea:placeholder-shown)) .probe {width:152px;}
</style>"""
    steps = []
    for action, field, width, height in [
        (None, 170, 115, 46),
        ({"key": "Tab"}, 170, 115, 46),
        ({"type": "x"}, 140, 80, 46),
        ({"key": "Backspace"}, 170, 115, 46),
        ({"type": " "}, 140, 80, 46),
        ({"key": "Tab"}, 140, 80, 46),
        ({"key": "Tab"}, 140, 80, 46),
        ({"type": "y"}, 140, 152, 32),
        ({"key": "Backspace"}, 140, 80, 46),
    ]:
        if action:
            steps.append(action)
        steps.append({"assertBounds": dict(label="First", width=field, height=40, tolerance=0)})
        steps.append({"assertBounds": dict(label="Probe", width=width, height=height, tolerance=0)})
    yield "placeholder", source, steps, None, {}, "placeholder visibility across self, sibling, child and descendant passed"

    source = """<template>
<window width="400px" height="400px">
  <button class="probe opposite">Default</button>
  <div dir="rtl" class="override">
    <button class="probe">Inherited</button>
    <button class="probe" dir="ltr">Reset</button>
  </div>
</window>
</template>
<style>
.opposite {direction:rtl;}
.override {direction:ltr;}
.probe {width:80px;height:30px;}
.probe:dir(ltr) {width:110px;}
.probe:where(:dir(RTL)) {width:140px;}
.probe:not(:dir(ltr)) {height:42px;}
.probe[dir=ltr] {height:48px;}
</style>"""
    steps = [{"assertBounds": dict(label=label, width=w, height=h, tolerance=0)}
             for label, w, h in [("Default",110,30),("Inherited",140,42),("Reset",110,48)]]
    yield "direction", source, steps, None, {}, "semantic direction inheritance and CSS overrides passed"

    source = """<template>
<window width="400px" height="400px">
  <button class="probe">Compound</button>
</window>
</template>
<style>
.probe {width:100px;height:40px;}
.probe:hover { &:focus {width:135px;} }
.probe:active:focus {height:60px;}
</style>"""
    steps = []
    for action, point, w, h in [
        ("pointerMove", [32, 30], 100, 40),
        ("pointerDown", [32, 30], 135, 60),
        ("pointerUp", [32, 30], 135, 40),
        ("pointerMove", [250, 200], 100, 40),
    ]:
        steps.append({action: point})
        steps.append({"assertBounds": dict(label="Compound", width=w, height=h, tolerance=0)})
    yield "pointer", source, steps, None, {}, "concurrent pointer and focus states passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="group">
    <input type="checkbox" aria-label="Skip" v-model="state.skipped"/>
    <input type="text" aria-label="Include" v-model="state.included"/>
    <button class="probe">Result</button>
  </div>
</window>
</template>
<style>
.group {display:flex;flex-direction:column;align-items:flex-start;}
.probe {width:100px;height:40px;}
.group:has(input:not([type=radio],[type=checkbox]):focus,select:focus) .probe {width:150px;}
.probe:nth-child(2 of :not([type=checkbox],textarea)) {height:56px;}
</style>"""
    steps = []
    for width in (100, 100, 150, 100):
        if steps:
            steps.append({"key": "Tab"})
        steps.append({"assertBounds": dict(label="Result", width=width, height=56, tolerance=0)})
    source='<script lang="rust">#[derive(Default)] struct State {skipped:bool,included:String}</script>'+source
    yield "exclusions", source, steps, None, {}, "relative exclusions with focus and filtered ranks passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="group">
    <input type="checkbox" aria-label="Toggle" v-model="state"/>
    <button class="item" :class="{ muted: state }">Item</button>
    <button class="probe">Result</button>
  </div>
</window>
</template>
<script lang="rust">type State=bool;</script>
<style>
.group {display:flex;flex-direction:column;align-items:flex-start;}
.probe {width:80px;height:32px;}
.item {width:90px;height:36px;}
.group:has(>input:not(:checked)) .item {width:120px;}
.group:has(.item:not(.muted,:focus)) .probe {height:48px;}
.probe:nth-child(3 of :not(:checked)) {width:140px;}
</style>"""
    steps = []
    for key, item, width, height in [
        (None, 120, 140, 48), ("Tab", 120, 140, 48), ("Space", 90, 80, 32),
        ("Space", 120, 140, 48), ("Tab", 120, 140, 32), ("Tab", 120, 140, 48),
    ]:
        if key:
            steps.append({"key": key})
        steps.append({"assertBounds": dict(label="Item", width=item, height=36, tolerance=0)})
        steps.append({"assertBounds": dict(label="Result", width=width, height=height, tolerance=0)})
    yield "class", source, steps, None, dict(class_binding=True), "negated state and local class changes passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="panel"><div class="group">
    <div class="row"><input type="checkbox" aria-label="First" v-model="state.first"/></div>
    <div class="row"><div class="inner"><input type="checkbox" aria-label="Last" v-model="state.last"/></div></div>
  </div>
  <button class="probe">Result</button></div>
</window>
</template>
<script lang="rust">#[derive(Default)] struct State { first:bool, last:bool }</script>
<style>
.group {display:flex;flex-direction:column;}
.probe {width:80px;height:32px;}
.panel:has(> .group > .row:last-child > :is(.inner,.other) > input:checked) .probe {width:160px;}
.panel:has(> .group > .row:last-child input:checked) .probe {height:44px;}
.panel:has(> .group > .row:last-child > input:checked) .probe {height:90px;}
</style>"""
    steps = []
    for key, width, height in [
        (None, 80, 32), ("Tab", 80, 32), ("Space", 80, 32),
        ("Tab", 80, 32), ("Space", 160, 44), ("Space", 80, 32),
    ]:
        if key:
            steps.append({"key": key})
        steps.append({"assertBounds": dict(label="Result", width=width, height=height, tolerance=0)})
    yield "paths", source, steps, None, {}, "relative paths preserve ancestor identity, depth and rank"

    source = r"""<template>
<window width="400px" height="400px">
  <input class="mode:toggle" type="checkbox" aria-label="Outside" v-model="state.outside"/>
  <div class="panel">
    <input class="mode:toggle" type="checkbox" aria-label="Inside" v-model="state.inside"/>
  </div>
  <button class="probe">Theme</button>
  <button class="rank">Priority</button>
</window>
</template>
<script lang="rust">#[derive(Default)] struct State { outside:bool, inside:bool }</script>
<style>
:root {--priority:110px;}
.mode\:toggle {
    :where(:root:has(&:checked)) {--width:140px;--priority:210px;}
}
.panel {
    & > .mode\:toggle:checked {
        :root:has(&) {--height:52px;}
    }
}
.probe {width:var(--width,80px);height:var(--height,32px);}
.rank {width:var(--priority);height:30px;}
</style>"""
    steps = []
    for key, width, height in [
        (None, 80, 32), ("Tab", 80, 32), ("Space", 140, 32),
        ("Space", 80, 32), ("Tab", 80, 32), ("Space", 140, 52), ("Space", 80, 32),
    ]:
        if key:
            steps.append({"key": key})
        steps.append({"assertBounds": dict(label="Theme", width=width, height=height, tolerance=0)})
        steps.append({"assertBounds": dict(label="Priority", width=110, height=30, tolerance=0)})
    yield "references", source, steps, None, {}, "nested references, root tokens and zero specificity passed"

    source = r"""<template>
<window width="400px" height="400px">
  <div>
    <input type="checkbox" aria-label="Outside" class="mode:toggle" v-model="state.outside"/>
    <button class="near">Outside result</button>
    <div class="side"><button class="leaf">Outside leaf</button></div>
  </div>
  <div class="wrap">
    <input type="checkbox" aria-label="Inside" class="mode:toggle" v-model="state.inside"/>
    <button class="near">Inside result</button>
    <div class="side"><button class="leaf">Inside leaf</button></div>
  </div>
</window>
</template>
<script lang="rust">#[derive(Default)] struct State { outside:bool, inside:bool }</script>
<style>
.near {width:80px;height:30px;}
.leaf {width:90px;height:30px;}
.wrap { & > .mode\:toggle {
    &:checked + .near {width:130px;}
    :where(&:checked ~ .side) > .leaf {height:46px;}
    :where(&:checked ~ .side > .leaf) {width:190px;}
} }
</style>"""
    steps = []
    for keys, w, h in [
        ([], 80, 30), (["Tab", "Space"], 80, 30),
        (["Tab", "Tab", "Tab", "Space"], 130, 46), (["Space"], 80, 30),
    ]:
        steps.extend({"key": key} for key in keys)
        for label, width, height in [("Outside result", 80, 30), ("Outside leaf", 90, 30),
                                     ("Inside result", w, 30), ("Inside leaf", 90, h)]:
            steps.append({"assertBounds": dict(label=label, width=width, height=height, tolerance=0)})
    yield "ancestry", source, steps, None, {}, "nested sibling ancestry and zero specificity passed"

    source = """<template>
<window width="400px" height="360px">
  <input type="checkbox" aria-label="Insert" v-model="state"/>
  <div class="wrap">
    <div class="slot"><div v-if="state"></div></div>
    <button class="result">Contents</button>
  </div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
.wrap {display:flex;flex-direction:column;align-items:flex-start;}
.slot::before {content:"x";}
.result {width:80px;height:30px;}
.wrap:has(> .slot:empty) > .result:is(:only-of-type) {width:120px;}
.wrap:has(.slot:not(:empty)) > .result:not(:empty) {height:48px;}
.result:where(:only-child) {width:150px;}
.slot:empty + .result {height:36px;}
</style>"""
    steps = []
    for keys, w, h in [([],120,36), (["Tab","Space"],80,48), (["Space"],120,36)]:
        steps.extend({"key": key} for key in keys)
        steps.append({"assertBounds": dict(label="Contents", width=w, height=h, tolerance=0)})
    yield "empty", source, steps, None, dict(conditional=True), "projected empty relations passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="strip">
    <button class="cell">First</button>
    <button class="cell">Middle</button>
    <button class="cell">Last</button>
  </div>
</window></template>
<style>
.strip {display:flex;flex-direction:column;align-items:flex-start;}
.cell {width:90px;height:40px;}
.strip { & > .cell {
    &:not(&:last-of-type) {width:120px;}
    &:not(&:first-of-type,&:last-of-type) {width:160px;}
} }
.strip > .cell.cell.cell {width:90px;}
.cell, .missing.unused { &:not(&:active) {height:50px;} }
.cell.cell.cell.cell {height:40px;}
</style>"""
    steps = []
    for action, height in [("pointerMove", 50), ("pointerDown", 40), ("pointerUp", 50)]:
        steps.append({action: [32, 30]})
        for label, w, h in [("First",120,height), ("Middle",160,50), ("Last",90,50)]:
            steps.append({"assertBounds": dict(label=label, width=w, height=h, tolerance=0)})
    yield "nesting", source, steps, None, {}, "logical nesting references and specificity passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="group"><button class="item" id="primary" aria-label="First" aria-current="page" tabindex="0">First</button></div>
  <div class="group" data-lock="yes"><button class="item" aria-current="false" data-lock="yes" tabindex="0">Second</button></div>
  <button class="item closed" tabindex="0">Third</button>
</window></template>
<style>
window,.group {display:flex;flex-direction:column;align-items:flex-start;}
.item {width:90px;height:40px;}
.item { &[tabindex]:focus:not(.closed,.item[data-lock]) {width:140px;} }
.item[id=primary][aria-label=First][aria-current=page]:not(:focus) {width:106px;}
.item[aria-current=false] {height:44px;}
.group { &:focus-within:not(.closed,.group[data-lock]) > .item {height:56px;} }
</style>"""
    steps = []
    for i in range(4):
        if i:
            steps.append({"key":"Tab"})
        for label in ("First", "Second", "Third"):
            enabled = label == "First" and i == 1
            w = 140 if enabled else 106 if label == "First" else 90
            h = 56 if enabled else 44 if label == "Second" else 40
            steps.append({"assertBounds":dict(label=label, width=w, height=h, tolerance=0)})
    yield "compound", source, steps, None, {}, "nested focus and compound exclusions passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="tabs">
    <div class="source"><input type="checkbox" aria-label="Toggle" v-model="state"/></div>
    <button class="panel">Adjacent</button>
    <button class="panel">Later</button>
    <button class="source" aria-current="page">Source</button>
    <button class="panel">Current</button>
    <button class="source" aria-current="false">Source</button>
    <button class="panel">Excluded</button>
  </div>
  <button class="source" aria-current="page">Source</button>
  <button class="panel">Outside</button>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
window,.tabs {display:flex;flex-direction:column;align-items:flex-start;}
.panel {width:80px;height:30px;}
.source { &:is(.tabs > .source) {
    &:has(:checked), &:is(.chosen,[aria-current]:not([aria-current=false],[aria-current=""])) {
        & + .panel {width:136px;}
    }
    &:has(> input:checked) { & ~ .panel {height:40px;} }
} }
</style>"""
    steps = []
    for keys, on in [([],False), (["Tab","Space"],True), (["Space"],False)]:
        steps.extend({"key": key} for key in keys)
        for label in ("Adjacent", "Later", "Current", "Excluded", "Outside"):
            width = 136 if label == "Current" or (on and label == "Adjacent") else 80
            height = 40 if on and label != "Outside" else 30
            steps.append({"assertBounds":dict(label=label, width=width, height=height, tolerance=0)})
    yield "sibling", source, steps, None, {}, "dependent sibling source and rollback passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="row"><progress aria-label="Waiting"></progress><button>Pending</button></div>
  <div class="row"><progress aria-label="Zero" value="0" max="4"></progress><button>Started</button></div>
  <div class="row"><progress aria-label="Done" role="progressbar" value="4" max="4"></progress><button>Finished</button></div>
</window></template>
<style>
window,.row {display:flex;flex-direction:column;align-items:flex-start;}
progress {appearance:none;width:80px;height:14px;}
progress:indeterminate {width:130px;}
progress[value="0"][max="4"] {width:105px;}
progress[role=progressbar] {height:21px;}
progress[aria-valuemax],progress[aria-valuenow] {height:29px;}
button {width:80px;height:32px;}
.row:has(> progress:indeterminate) button {width:144px;}
progress:indeterminate + button {height:41px;}
</style>"""
    steps = [{"assertBounds":dict(label=label, width=w, height=h, tolerance=0)}
             for label,w,h in [("Waiting",130,14), ("Zero",105,14), ("Done",80,21),
                               ("Pending",144,41), ("Started",80,32), ("Finished",80,32)]]
    yield "progress", source, steps, None, {}, "progress value presence and authored attributes passed"

    source = """<template>
<window width="400px" height="400px">
  <div class="row">
    <button class="field active" title="Button">Direct</button>
    <div class="field"><button>Descendant</button></div>
    <div class="wrapper"><button class="field">Nested</button></div>
  </div>
  <button class="field active" title="Outside">Outside</button>
</window></template>
<style>
window,.row,.wrapper,.field {display:flex;flex-direction:column;align-items:flex-start;}
button {width:80px;height:30px;}
.row > .field {
    button& {width:121px;}
    .active[title]&:focus {height:46px;}
    & button {width:104px;}
}
.field,.missing.other {button& {height:36px;}}
button.field {height:30px;}
</style>"""
    steps = []
    for i in range(3):
        if i:
            steps.append({"key":"Tab"})
        for label,w,h in [("Direct",121,46 if i==1 else 36),("Descendant",104,30),
                          ("Nested",80,36),("Outside",80,36)]:
            steps.append({"assertBounds":dict(label=label,width=w,height=h,tolerance=0)})
    yield "prefix", source, steps, None, {}, "attached nesting prefix, ancestor edges and list specificity passed"

    for viewport_width in (240,400):
        source = """<template><window width="WIDTHpx" height="400px">
<button>Bound</button><button>Floor</button><button>Reverse</button><button>Override</button>
</window></template><style>
body {margin:0;}
window {display:flex;flex-direction:column;align-items:flex-start;padding:0 10px;}
button {--cap:300px;width:clamp(48px,var(--cap),100%);height: min(10vh,50px);}
button:nth-child(2) {width:max(150px,50%);}
button:nth-child(3) {width:clamp(100px,50vw,40px);}
button:nth-child(4) {width:88px;}
</style>""".replace("WIDTH",str(viewport_width))
        inner = viewport_width - 20
        steps = [{"assertBounds":dict(label=label,width=w,height=40,tolerance=0)}
                 for label,w in [("Bound",min(inner,300)),("Floor",max(150,inner//2)),
                                 ("Reverse",100),("Override",88)]]
        yield f"dimensions-{viewport_width}", source, steps, None, dict(viewport_width=viewport_width), "dimension comparisons"

    source = """<template>
<window width="400px" height="400px">
<input type="checkbox" aria-label="Insert" v-model="state"/>
<div class="row"><div v-if="state"></div>
<button aria-label="Source" tabindex="0">Source</button><button class="next">Next</button><button class="last">Last</button>
</div></window></template>
<script lang="rust">type State=bool;</script>
<style>
.row {display:flex;flex-direction:column;align-items:flex-start;}
button {width:80px;height:30px;}
.row {
  & [tabindex]:first-child + .next {width:110px;}
  & button:nth-child(2) + .next {height:42px;}
  & [tabindex]:nth-last-child(3) ~ .last {height:45px;}
  & [tabindex]:first-child:focus:not(:focus-visible) ~ .last {width:137px;}
  & [tabindex]:first-child:focus-visible ~ .last {width:123px;}
}
</style>"""
    steps = []
    for event,w in [(None,80),({"click":"Source"},137),({"click":"Insert"},80),
                    ({"click":"Source"},80),({"click":"Insert"},80),({"key":"Tab"},123)]:
        if event:
            steps.append(event)
        inserted = sum(s.get("click")=="Insert" for s in steps)%2
        steps.append({"assertBounds":dict(label="Next",width=80 if inserted else 110,
                                         height=42 if inserted else 30,tolerance=0)})
        steps.append({"assertBounds":dict(label="Last",width=w,height=45,tolerance=0)})
    yield "ranked", source, steps, None, dict(conditional=True), "ranked siblings with focus and remount"

    source = """<template><window width="400px" height="400px">
<input type="checkbox" class="switch" aria-label="Switch" v-model="state.open"/>
<div class="panel"></div>
<input type="checkbox" class="alternate" aria-label="Alternate" v-model="state.other"/>
<button>Probe</button></window></template>
<script lang="rust">#[derive(Default)] struct State {open:bool,other:bool}</script>
<style>
.panel { &.open, &[open], .switch:checked + & {
    :root:has(&) {--w:132px;}
} }
.alternate:checked,.missing.high.rank {
    :root:has(&) {--h:48px;}
}
:root:not(.off):not(.hidden) {--h:32px;}
button {width:var(--w,80px);height:var(--h);}
</style>"""
    steps = []
    for event,w,h in [(None,80,32),("Switch",132,32),("Alternate",132,48),
                      ("Switch",80,48),("Alternate",80,32)]:
        if event:
            steps.append({"click":event})
        steps.append({"assertBounds":dict(label="Probe",width=w,height=h,tolerance=0)})
    yield "lists", source, steps, None, {}, "nested relative lists, sibling dependency and specificity"

    # An empty token list suppresses var() fallback. Observe the inherited token
    # on a separate element without overriding the original modal's CSS.
    controller = '' if direct_focus else '<input type="checkbox" aria-label="Controller" v-model="state"/>'
    source = """<template><window width="400px" height="400px">""" + controller + """
<input type="checkbox" class="modal-toggle" aria-label="Toggle" v-model="state"/>
<div class="modal"></div>
<button>Probe</button></window></template>
<script lang="rust">type State=bool;</script>
<style src="modal.css"></style><style>
button {width:calc(100px var(--page-scroll-lock, + 20px));height:32px;}
</style>"""
    steps = []
    for event,w in [("Tab",120),("Space",100),("Space",120)]:
        steps.append({"key":event})
        steps.append({"assertBounds":dict(label="Probe",width=w,height=32,tolerance=0)})
    yield "modal", source, steps, None, dict(shared_checks=not direct_focus), "modal root variable"

    source = """<template><window width="400px" height="400px">
<input type="checkbox" aria-label="Toggle" v-model="state.invalid"/>
<div class="group">
  <input class="field" aria-label="Field" :aria-invalid="state.invalid" v-model="state.text"/>
  <button>Hint</button>
</div>
<button class="result">Result</button>
</window></template>
<script lang="rust">#[derive(Default)] struct State {invalid:bool,text:String}</script>
<style>
.group {display:flex;flex-direction:column;align-items:flex-start;}
.field {width:80px;height:32px;box-sizing:border-box;}
.field[aria-invalid] {height:36px;}
.field[ARIA-INVALID="TRUE" i] {width:140px;}
button {width:80px;height:30px;}
.group:has([aria-invalid]:not([aria-invalid=false])) button {width:124px;}
[aria-invalid=false] + button {height:40px;}
.group:has([aria-invalid]:not([aria-invalid=false])) { & ~ .result {width:120px;} }
</style>"""
    steps = []
    for i in range(3):
        if i:
            steps.append({"click":"Toggle"})
        for label,w,h in [("Field",140 if i==1 else 80,36),("Hint",124 if i==1 else 80,30 if i==1 else 40),
                          ("Result",120 if i==1 else 80,30)]:
            steps.append({"assertBounds":dict(label=label,width=w,height=h,tolerance=0)})
    yield "aria", source, steps, None, dict(aria_binding=True), "bound ARIA attributes"

    source = """<template><window width="400px" height="400px">
<div class="root">
  <div class="line"><input type="checkbox" aria-label="First" v-model="state.first"/></div>
  <button>Outer</button>
  <div class="inner">
    <div class="line"><input type="checkbox" aria-label="Second" v-model="state.second"/></div>
    <button>Inner</button>
  </div>
</div>
<div class="inner">
  <div class="line"><input type="checkbox" aria-label="Outside" v-model="state.outside"/></div>
  <button>Other</button>
</div>
</window></template>
<script lang="rust">#[derive(Default)] struct State {first:bool,second:bool,outside:bool}</script>
<style>
window,div {display:flex;flex-direction:column;align-items:flex-start;}
button {width:80px;height:32px;}
.root,.missing.strong {
  :is(&,& :is(.inner,.unused)):has(> .line > input:checked) {
    & > button {width:144px;}
  }
  :where(&,& .inner) > button {height:72px;}
}
.root button {width:92px;}
button {height:32px;}
</style>"""
    steps = []
    for event,a,b in [(None,92,92),("First",144,92),("Second",144,144),
                      ("First",92,144),("Outside",92,144),("Second",92,92)]:
        if event:
            steps.append({"click":event})
        for label,w in [("Outer",a),("Inner",b),("Other",80)]:
            steps.append({"assertBounds":dict(label=label,width=w,height=32,tolerance=0)})
    yield "subjects", source, steps, None, {}, "nested logical subjects with live child paths"

    source = """<template><window width="400px" height="400px">
<input type="checkbox" aria-label="Toggle" v-model="state"/>
<div class="row"><div class="item" :class="{muted:state}"></div><button>Dynamic</button></div>
<div class="row"><div v-if="state"></div><div class="muted"></div><button>Shifted</button></div>
<div class="row"><button>Alone</button></div>
</window></template>
<script lang="rust">type State=bool;</script>
<style>
window,.row {display:flex;flex-direction:column;align-items:flex-start;}
.row > :not(.muted:first-child) + button {width:126px;}
.row > :not(:first-of-type) ~ button {height:45px;}
.row button {width:80px;height:30px;}
</style>"""
    steps = []
    for i in range(3):
        if i:
            steps.append({"click":"Toggle"})
        for label,w,h in [("Dynamic",80 if i==1 else 126,30),("Shifted",126 if i==1 else 80,45 if i==1 else 30),
                          ("Alone",80,30)]:
            steps.append({"assertBounds":dict(label=label,width=w,height=h,tolerance=0)})
    yield "negation", source, steps, None, dict(conditional=True, class_binding=True), "negated source rank, class changes and mounted siblings"


def fixture_roots(out, models, name, source, direct_focus):
    # These fixtures have a single inline Rust model. Keep one dev entry for
    # identical model text, named after its first case in the fixed inventory.
    _, rust, body = source.partition('<script lang="rust">')
    if not rust:
        return out, out
    model = body.split("</script>", 1)[0]
    owner = models.setdefault(model, name)
    slot = "modal-focus" if name == "modal" and direct_focus else name
    return (rust_fixture(out / "models" / owner, "required", name),
            rust_fixture(out, "off", slot))


def main():
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Enable Python assertions")
    out = Path(__file__).resolve().parents[2] / "target/css-relations"
    out.mkdir(exist_ok=True, parents=True)
    path = sys.argv[sys.argv.index("--browser")+1] if "--browser" in sys.argv else None
    direct_focus = "--modal-focus" in sys.argv
    models = {}
    with chrome(path) as browser:
        for name, source, steps, theme, reference, label in fixtures(direct_focus):
            roots = fixture_roots(out, models, name, source, direct_focus)
            if name == "modal":
                reference["sheet"] = modal_sheet()
            for root in dict.fromkeys(roots):
                (root / "App.rv").write_text(source, encoding="utf8")
                (root / "steps.json").write_text(json.dumps(steps), encoding="utf8")
                if name == "modal":
                    (root / "modal.css").write_bytes(reference["sheet"])
            options = ["--theme", theme] if theme else []
            hosts = NativeHosts()
            for mode, root in zip(("required", "off"), roots, strict=True):
                run = hosts.run(Path(sys.argv[1]).resolve(), root, mode, *options)
                if run.returncode:
                    raise RuntimeError((mode, label, (run.stdout + run.stderr)[:2200]))
                print(mode, label)
            if browser and reference is not None:
                compare_browser(browser, source, steps, **reference)
                print("Chrome", name, "bounds passed")
            if name == "modal":
                for root in roots:
                    assert (root / "modal.css").read_bytes() == reference["sheet"]


if __name__ == "__main__":
    main()
