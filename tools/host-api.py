"""Run the same script-host contract in Rust, TypeScript and JavaScript."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
example = Path(__file__).resolve().parents[1] / "examples/host-api"


def run(*args):
    proc = subprocess.run([cli, *args, "--json"], capture_output=True, encoding="utf-8")
    if proc.returncode:
        raise RuntimeError(proc.stdout + proc.stderr)
    data = json.loads(proc.stdout)
    assert data["ok"], data
    return data


def exercise(entry, engine, scenario):
    result = run("test", entry, "--engine", engine, "--scenario", scenario)
    assert result["requiresVm"] == (engine != "native")
    assert len(result["steps"]) == len(json.loads(scenario.read_text(encoding="utf-8")))
    assert all(s["ok"] for s in result["steps"])
    print(entry.name, engine, len(result["steps"]))
    return result["steps"]


# Anonymous rendering boxes must never change element order or exposed ancestry.
with tempfile.TemporaryDirectory() as folder:
    path = Path(folder)
    markup = """<template><window width="360px" height="320px">
    <button @click="check()">Probe</button><text>{{ status }}</text>
    <div class="box" id="empty"/>
    <details open><summary>More</summary><button id="child">Child</button></details>
    </window></template>
    <style>
    .box { width:20px; height:20px }
    .box::before { content:""; width:4px; height:4px }
    .box::after { content:""; width:4px; height:4px }
    details::details-content { display:flex; padding:4px }
    </style>"""
    native = """<script lang="rust">
    #[derive(Default)]
    struct State {status:String}
    impl State {
        fn check(&mut self,tasks:&mut Tasks<Self>){
            let doc=tasks.host().document();
            let Some(empty)=doc.get_element_by_id("empty") else{return};
            let Some(child)=doc.get_element_by_id("child") else{return};
            let Some(owner)=child.parent_element() else{return};
            if empty.child_element_count()==0 && empty.query_selector_all("*").unwrap().is_empty()
                && child.child_element_count()==0 && owner.child_element_count()==2
                && owner.local_name().as_deref()==Some("details")
                && doc.query_selector_all("details > button").unwrap().len()==1
                && child.previous_element_sibling().and_then(|n|n.local_name()).as_deref()==Some("summary")
            { self.status="passed".into(); }
        }
    }
    </script>"""
    script = """<script setup lang="ts">
    import {document} from "ruvue/host"
    const status=ref("")
    function check(){
        const empty=document.getElementById("empty"), child=document.getElementById("child")
        if(empty.children.length===0 && empty.querySelectorAll("*").length===0
           && child.childElementCount===0 && child.parentElement.children.length===2
           && child.parentElement.localName==="details"
           && document.querySelectorAll("details > button").length===1
           && child.previousElementSibling.localName==="summary")status.value="passed"
    }
    </script>"""
    scenario=path / "probe.json"
    scenario.write_text('[{"click":"Probe"},{"assertVisible":"passed"}]',encoding="utf8")
    for engine in ("native","quickjs","v8"):
        entry=path / "ElementTree.rv"
        entry.write_text(markup + (native if engine=="native" else script),encoding="utf8")
        exercise(entry,engine,scenario)

    # A generated CSS box cannot own a pointer hit. The native viewport
    # still owns the window's key listener when CSS inserts html/body.
    event_markup="""<template>
      <window width="320px" height="240px" @keydown.capture.prevent="key($event.code)">
        <div id="owner" class="hit" @pointerdown.self="hit()"/>
        <button>Test</button><text>Log {{ message }}</text>
      </window>
    </template>
    <style>body{margin:0}.hit{width:80px;height:80px}.hit::before{content:"";width:56px;height:56px}</style>"""
    event_rust="""<script lang="rust">
    #[derive(Default)]
    struct State {message:String}
    impl State {
        fn hit(&mut self){self.message="owner".into()}
        fn key(&mut self,code:String){self.message=code}
    }
    </script>"""
    event_script="""<script setup lang="ts">
    const message=ref("")
    function hit(){message.value="owner"}
    function key(code:string){message.value=code}
    </script>"""
    scenario.write_text(json.dumps([
        {"pointerDown":[20,20]},{"pointerUp":[20,20]},{"assertVisible":"Log owner"},
        {"focus":"Test"},{"keyEdge":{"key":"A","code":"KeyA","pressed":True,"shift":True}},
        {"assertVisible":"Log KeyA"}]),encoding="utf8")
    for engine in ("native","quickjs","v8"):
        entry=path / "ElementEvents.rv"
        entry.write_text(event_markup+(event_rust if engine=="native" else event_script),encoding="utf8")
        exercise(entry,engine,scenario)

cap = run("capabilities")
assert cap["scriptHost"]["window"]["returns"] == "queued"
types = (example.parents[1] / "types/ruvue.d.ts").read_text(encoding="utf-8")
dispatch = (example.parents[1] / "types/dispatch.d.ts").read_text(encoding="utf-8")
assert cap["scriptHost"]["scriptDispatch"]["constructors"] == ["Event","CustomEvent"]
for mod in ("ruvue/host", "ruvue/timers"):
    for name in cap["modules"][mod]:
        if mod == "ruvue/host" and name in ("Event", "CustomEvent"):
            assert f"export class {name}" in dispatch, name
        else:
            assert name in types, name
exercise(example / "App.rv", "native", example / "smoke.json")
exercise(example / "Drawing.rv", "native", example / "drawing.json")
exercise(example / "Scoped.rv", "native", example / "scoped.json")
fixtures = example.parents[1] / "apps/cli/tests/fixtures"
exercise(fixtures / "WebReady.rv","native",fixtures / "web-frame.json")
for engine in ("quickjs","v8"):
    exercise(fixtures / "WebFrame.rv",engine,fixtures / "web-frame.json")
    exercise(fixtures / "NestedReveal.rv",engine,fixtures / "nested-reveal.json")
for scale in ("1","2"):
    checked = run("test", fixtures / "CollectionEdges.rv", "--engine", "native", "--scale", scale,
                  "--scenario", fixtures / "collection-edges.json")
    assert len(checked["steps"]) == 4 and all(s["ok"] for s in checked["steps"])
    print("CollectionEdges.rv", scale, 4)
exercise(example / "Collections.rv", "native", example / "collections.json")
exercise(example / "Rows.rv", "native", example / "rows.json")
with tempfile.TemporaryDirectory() as temp:
    component = (fixtures / "WebFrame.rv").read_text(encoding="utf-8")
    (Path(temp) / "Panel.rv").write_text(component.replace('<window title="Frame contracts" width="320px" height="240px">','<div>').replace('</window>', '</div>'),encoding="utf-8")
    mixed = Path(temp) / "Mixed.rv"
    mixed.write_text('''<template><window width="320px" height="240px"><Panel/></window></template>
<script lang="rust">
use crate::views::Panel;
#[derive(Default)]
struct State {}
</script>''',encoding="utf-8")
    for engine in ("quickjs","v8"):
        exercise(mixed,engine,fixtures / "web-frame.json")
    js = Path(temp) / "JavaScript.rv"
    ts = example / "Script.rv"
    js.write_text(ts.read_text(encoding="utf-8").replace('lang="ts"', 'lang="js"'), encoding="utf-8")
    for engine in ("quickjs", "v8"):
        exercise(fixtures / "EventIdentity.rv", engine, fixtures / "event-identity.json")
        exercise(example / "Limits.rv", engine, example / "limits.json")
        for name, scenario in (("CollectionsScript", "collections"), ("ScopedScript", "scoped"), ("Inspect", "inspect")):
            source = example / (name + ".rv")
            converted = Path(temp) / (name + ".rv")
            converted.write_text(source.read_text(encoding="utf-8").replace('lang="ts"', 'lang="js"'), encoding="utf-8")
            for script in (source, converted):
                exercise(script, engine, example / (scenario + ".json"))
        steps = exercise(example / "Controlled.rv", engine, example / "controlled.json")
        assert steps[-1]["semantics"]["value"] == "Ada", steps
        for path in (ts, js):
            exercise(path, engine, example / "smoke.json")
