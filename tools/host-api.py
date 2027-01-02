"""Run native Rust host contracts and check each scenario action."""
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
    markup = """<template width="360px" height="320px">
    <button @click="check()">Probe</button><text>{{ status }}</text>
    <div class="box" id="empty"/>
    <details open><summary>More</summary><button id="child">Child</button></details>
    </template>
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
    scenario=path / "probe.json"
    scenario.write_text('[{"click":"Probe"},{"assertVisible":"passed"}]',encoding="utf8")
    entry = path / "ElementTree.rv"
    entry.write_text(markup + native, encoding="utf8")
    exercise(entry, "native", scenario)

    # A generated CSS box cannot own a pointer hit. The native viewport
    # still owns the window's key listener when CSS inserts html/body.
    event_markup="""<template width="320px" height="240px" @keydown.capture.prevent="key($event.code)">
        <div id="owner" class="hit" @pointerdown.self="hit()"/>
        <button>Test</button><text>Log {{ message }}</text>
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
    scenario.write_text(json.dumps([
        {"pointerDown":[20,20]},{"pointerUp":[20,20]},{"assertVisible":"Log owner"},
        {"focus":"Test"},{"keyEdge":{"key":"A","code":"KeyA","pressed":True,"shift":True}},
        {"assertVisible":"Log KeyA"}]),encoding="utf8")
    entry = path / "ElementEvents.rv"
    entry.write_text(event_markup + event_rust, encoding="utf8")
    exercise(entry, "native", scenario)

cap = run("capabilities")
window = cap["nativeHost"]["window"]
assert window["commandResult"] == "queued, not completion"
assert "Unavailable" in window["observationResult"]
assert {"show", "hide", "restore", "unmaximize"} <= set(window["commands"])
assert {"is_visible", "get_child_windows"} <= set(window["observations"])
assert {"focus", "blur", "enterFullScreen", "leaveFullScreen"} <= set(window["transitionEvents"])
exercise(example / "App.rv", "native", example / "smoke.json")
exercise(example / "Drawing.rv", "native", example / "drawing.json")
exercise(example / "Scoped.rv", "native", example / "scoped.json")
fixtures = example.parents[1] / "apps/cli/tests/fixtures"
exercise(fixtures / "WebReady.rv","native",fixtures / "web-frame.json")
exercise(fixtures / "NestedReveal.rv", "native", fixtures / "nested-reveal.json")
for scale in ("1","2"):
    checked = run("test", fixtures / "CollectionEdges.rv", "--engine", "native", "--scale", scale,
                  "--scenario", fixtures / "collection-edges.json")
    assert len(checked["steps"]) == 4 and all(s["ok"] for s in checked["steps"])
    print("CollectionEdges.rv", scale, 4)
exercise(example / "Collections.rv", "native", example / "collections.json")
exercise(example / "Rows.rv", "native", example / "rows.json")
with tempfile.TemporaryDirectory() as temp:
    component = (fixtures / "WebReady.rv").read_text(encoding="utf-8")
    (Path(temp) / "Panel.rv").write_text(component.replace('<template title="Web readiness" width="320px" height="240px">','<template><div>').replace('</template>', '</div></template>'),encoding="utf-8")
    composed = Path(temp) / "Composed.rv"
    composed.write_text('''<template width="320px" height="240px"><Panel/></template>
<script lang="rust">
use crate::views::Panel;
#[derive(Default)]
struct State {}
</script>''',encoding="utf-8")
    exercise(composed, "native", fixtures / "web-frame.json")
exercise(fixtures / "EventIdentity.rv", "native", fixtures / "event-identity.json")
for name in ("Limits", "Inspect"):
    exercise(example / (name + ".rv"), "native", example / (name.lower() + ".json"))
steps = exercise(example / "Controlled.rv", "native", example / "controlled.json")
assert steps[-1]["semantics"]["value"] == "Ada", steps
