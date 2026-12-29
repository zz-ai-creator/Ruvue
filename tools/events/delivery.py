"""Check observable listener delivery from host actions in one view per engine."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tomllib

from matrix import verify_steps

HERE = Path(__file__).resolve().parent
SNAPSHOT = runpy.run_path(str(HERE.parent / "ruvis_snapshot.py"))
RUST = """<script lang="rust">
#[derive(Default)]
struct State { log:String, draft:String, flipped:bool, opened:bool, source:String }
impl State {
    fn record(&mut self, e:Event){
        let name = e.event_type();
        if !self.log.split_whitespace().any(|n| n == name) {
            self.log.push(' ');
            self.log.push_str(&name);
        }
    }
    fn accept(&mut self){}
    fn flip(&mut self){self.flipped = !self.flipped;}
    fn open(&mut self){self.opened = true;}
    fn swap(&mut self){self.source = if self.source == "./shape.svg" {"./missing.png"}else{"./shape.svg"}.into();}
    fn enter(&mut self, tasks:&mut Tasks<Self>){tasks.host().window(app::Window::Fullscreen(true));}
}
</script>
"""
SCRIPT = """<script setup lang="js">
import { currentWindow } from "ruvue/host"
const log = ref("")
const draft = ref("")
const flipped = ref(false)
const opened = ref(false)
const source = ref("")
function record(e) {
    if (!log.value.split(" ").includes(e.type)) log.value += " " + e.type
}
function accept(){}
function flip(){flipped.value = !flipped.value}
function open(){opened.value = true}
function swap(){source.value = source.value === "./shape.svg" ? "./missing.png" : "./shape.svg"}
function enter(){currentWindow({fullscreen:true})}
</script>
"""
VIEW = """<template>
  <window width="980px" height="880px" LISTENERS>
    <button style="width:160px;height:64px">Tap</button>
    <text style="user-select:text;width:160px;height:36px">Selectable</text>
    <div class="panel"><div class="content"/></div>
    <div class="region" draggable="true">Source</div>
    <div class="region" @dragover.prevent="accept()" @drop.prevent="accept()">Target</div>
    <form aria-label="Details">
      <input aria-label="Name" name="name" v-model="draft" required />
      <button type="submit">Send</button>
      <button type="reset">Reset</button>
    </form>
    <button @click="open()">Dialog</button>
    <dialog v-model="opened" width="100%" height="100%"><button>Inside</button></dialog>
    <button type="button" popovertarget="panel">Show</button>
    <section id="panel" popover="auto"><button>Pop</button></section>
    <button @click="flip()">Flip</button>
    <div class="box" :class="{stopped:flipped}"/>
    <div class="finish"/>
    <button @click="swap()">Swap</button>
    <img :src="source" alt="Preview" width="32px" height="32px"/>
    <button @click="enter()">Enter</button>
    <text id="audit">Seen{{ log }}</text>
  </window>
</template>
<style>
.panel {width:200px;height:80px;overflow:auto;display:flex;flex-direction:column;}
.content {width:400px;height:280px;flex-shrink:0;}
.region {width:180px;height:60px;background:#aaaaaa;}
@keyframes fade {from{opacity:0}to{opacity:1}}
.box {width:32px;height:32px;background-color:red;animation:fade 200ms linear 4;opacity:1;transition:opacity 100ms linear 20ms;}
.finish {width:32px;height:32px;background-color:red;animation:fade 100ms linear 2;}
.stopped {animation:none;opacity:0;}
</style>
"""
STEPS = [
    {"advanceMs":250},{"click":"Flip"},{"advanceMs":60},{"click":"Flip"},{"advanceMs":250},
    {"pointerMove":[20,20]}, {"pointerDown":[20,20]}, {"pointerUp":[20,20]},
    {"pointerDown":[20,20]}, {"pointerUp":[20,20]}, {"pointerMove":[220,20]},
    {"auxClick":{"point":[20,20],"button":1}}, {"auxClick":{"point":[20,20],"button":2}},
    *json.loads((HERE/"touch.json").read_bytes())[:5],
    {"pointerDown":[20,78]},{"pointerUp":[20,78]},
    {"wheel":{"at":[20,130],"deltaY":60}}, {"advanceMs":200},
    {"pointerDown":[20,200]},{"pointerMove":[40,270]},{"pointerMove":[210,270]},
    {"pointerMove":[40,270]},{"pointerUp":[40,270]},
    {"click":"Send"},{"focus":"Name"},{"type":"Ada"},{"key":"Control+a"},
    {"key":"Control+c"},{"key":"Control+x"},{"key":"Control+v"},
    {"ime":{"preedit":"ni"}},{"ime":{"commit":"你"}},{"key":"Tab"},
    {"click":"Send"},{"click":"Reset"},{"click":"Show"},{"key":"Escape"},
    {"click":"Dialog"},{"key":"Escape"},{"click":"Swap"},{"click":"Swap"},
    {"setViewport":{"width":1010,"height":900,"scale":1}},{"click":"Enter"},{"tree":True}
]


BOUNDARY = """<template>
  <window width="480px" height="320px" @fullscreenchange="record" @fullscreenerror="record"
          @abort.capture="record" @load.capture="record" @error.capture="record">
    <DeliveryDriver/>
    <text id="audit">Seen{{ log }}</text>
  </window>
</template>
"""
RUST_BOUNDARY = """<script lang="rust">
use crate::views::DeliveryDriver;
#[derive(Default)]
struct State { log:String }
impl State {
    fn record(&mut self,e:Event) {
        self.log.push(' ');
        self.log.push_str(e.event_type());
    }
}
</script>
"""
SCRIPT_BOUNDARY = """<script setup lang="js">
import DeliveryDriver from "./DeliveryDriver.rv"
const log = ref("")
function record(e) { log.value += " " + e.type }
</script>
"""
OBSERVE = [{"advanceMs":10},{"click":"Observe"},{"advanceMs":10},{"tree":True}]

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def artifact(path, expected, verify):
    """Never rewrite inputs or receipts while checking a captured run."""
    if verify:
        actual = path.read_text("utf8") if isinstance(expected, str) else path.read_bytes()
        if actual != expected:
            raise RuntimeError(f"Evidence mismatch in {path}")
    elif isinstance(expected, str):
        path.write_text(expected, encoding="utf8")
    else:
        path.write_bytes(expected)


def prepare(cli, typescript, folder, verify):
    caps = folder / "capabilities.json"
    artifact(caps, subprocess.check_output([cli, "capabilities", "--json"]), verify)
    coverage = subprocess.check_output([
        "node", HERE / "name_coverage.cjs", typescript, caps, "--check-policy",
    ])
    artifact(folder / "coverage.json", coverage, verify)
    inventory = json.loads(coverage)
    html = inventory["maps"]["HTMLElementEventMap"]
    names = [n for n in inventory["events"] if n not in html["extra"]]
    if len(names) != html["shared"] or len(names) < 75 or inventory["routerOnly"]:
        raise RuntimeError(f"Check the supported HTML event inventory: {html}")
    for name in ("shape.svg", "DeliveryDriver.rv"):
        artifact(folder / name, (HERE / name).read_bytes(), verify)
    return names, html, inventory["typescript"]


def verify_delivery(data, path, names, boundary):
    logs = [n["label"] for n in data["steps"][-1]["elements"] if n.get("elementId") == "audit"]
    if len(logs) != 1 or not logs[0].startswith("Seen "):
        raise RuntimeError(f"Missing listener evidence in {path}: {logs}")
    heard = logs[0].split()[1:]
    if boundary:
        # One still-mounted cancellation, two actual changes and one duplicate observation.
        if sorted(heard) != ["abort", "fullscreenchange", "fullscreenchange"]:
            raise RuntimeError(f"Unexpected resource/window callbacks in {path}: {heard}")
    else:
        expected = set(names) - {"abort", "fullscreenchange"}
        if set(heard) != expected or len(heard) != len(expected):
            raise RuntimeError(f"Unexpected delivery in {path}: {expected ^ set(heard)}")
    return heard


def run(cli, folder, names, engine, lang, boundary, mode, revision, verify):
    native = engine == "native"
    prefix = "Observe" if boundary else "Delivery"
    entry = folder / (prefix + ("" if native else lang.upper()) + ".rv")
    scenario = folder / ("observe.json" if boundary else "drive.json")
    actions = OBSERVE if boundary else STEPS
    artifact(scenario, json.dumps(actions), verify)
    if boundary:
        source = (RUST_BOUNDARY if native else SCRIPT_BOUNDARY) + BOUNDARY
    else:
        listeners = "\n      ".join(f'@{name}.capture="record"' for name in names)
        source = (RUST if native else SCRIPT) + VIEW.replace("LISTENERS", listeners)
    if lang == "ts":
        source = source.replace('lang="js"', 'lang="ts"').replace("record(e)", "record(e: Event)")
    artifact(entry, source, verify)
    env = os.environ.copy()
    env.pop("RUVUE_DEV_HOST", None)
    cmd = [cli, "test", entry, "--scenario", scenario, "--json", "--motion", "no-preference"]
    if not native:
        cmd += ["--engine", engine]
        if not boundary:
            env["RUVUE_DEV_HOST"] = "required" if mode == "shared" else "off"
    if mode == "static-rust":
        cmd.append("--release")
    path = folder / f"{prefix}-{lang}-{engine}-{mode}.json"
    if not verify:
        with path.open("wb") as stream:
            result = subprocess.run(cmd, env=env, stdout=stream)
        if result.returncode:
            raise RuntimeError(f"Failed {path}: {path.read_text(encoding='utf8')[:1200]}")
    data = json.loads(path.read_bytes())
    actual = (data["engine"], data["execution"], data["requiresVm"])
    if actual != (engine, mode, not native) or data["diagnostics"] or Path(data["entry"]).resolve() != entry:
        raise RuntimeError(f"Unexpected host or diagnostics in {path}: {actual}")
    verify_steps(data, [next(iter(a)) for a in actions], path)
    exe = Path(data["executable"])
    lock = exe.parent / "Cargo.lock"
    sources = {pkg.get("source") for pkg in tomllib.loads(lock.read_text("utf8"))["package"]
               if pkg["name"] == "ruvis" or pkg["name"].startswith("ruvis-")}
    manifest = tomllib.loads(lock.with_name("Cargo.toml").read_text("utf8"))
    renderer = (lock.parent / manifest["dependencies"]["ruvis"]["path"]).resolve(strict=True)
    if (sources != {None} or renderer.parts[-2:] != ("crates", "ruvis")
            or SNAPSHOT["verify_snapshot"](renderer.parents[1]) != revision):
        raise RuntimeError(f"Wrong renderer in {lock}: {sources}")
    heard = verify_delivery(data, path, names, boundary)
    print(path.name, len(actions), "steps,", len(set(heard)), "distinct events", flush=True)
    return dict(engine=engine, language=lang, mode=mode, steps=len(actions), events=heard,
                trace=path.name, sha256=sha(path), host=sha(exe), lock=sha(lock),
                fixture=sha(entry), scenario=sha(scenario))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("typescript", type=Path, help="TypeScript package directory")
    parser.add_argument("--out", type=Path, default=HERE.parents[1] / "target/event-delivery")
    parser.add_argument("--extended", action="store_true", help="Also run static Rust and compiled scripts")
    parser.add_argument("--verify-only", action="store_true",
                        help="Recheck saved inputs, traces and host hashes without a build or replay")
    args = parser.parse_args()
    cli = args.cli.resolve()
    folder = args.out.resolve()
    if not args.verify_only:
        folder.mkdir(parents=True, exist_ok=True)
    revision = SNAPSHOT["verify_snapshot"](SNAPSHOT["LOCAL"])
    names, html, version = prepare(cli, args.typescript.resolve(), folder, args.verify_only)
    rows = []
    for boundary in (False, True):
        hosts = [("native", "rust", "rust-view")]
        if args.extended:
            hosts.append(("native", "rust", "static-rust"))
        for engine in ("quickjs", "v8"):
            for lang in ("js", "ts"):
                hosts.append((engine, lang, "rust-view" if boundary else "shared"))
                if args.extended and not boundary:
                    hosts.append((engine, lang, "compiled"))
        reference = None
        for engine, lang, mode in hosts:
            row = run(cli, folder, names, engine, lang, boundary, mode, revision, args.verify_only)
            rows.append(row)
            # The resource worker can complete on either side of a window observation.
            if not boundary and reference and row["events"] != reference:
                raise RuntimeError(f"First listener order diverged in {row['trace']}")
            reference = row["events"]
    evidence = {n: [r["trace"] for r in rows if n in r["events"]] for n in names}
    report = dict(cli=sha(cli), ruvis=revision, typescript=version, html=html,
                  standardDelivered=len(evidence), steps=sum(row["steps"] for row in rows),
                  driver=sha(folder / "DeliveryDriver.rv"),
                  coverage=sha(folder / "coverage.json"), groups=rows, evidence=evidence)
    artifact(folder / "delivery.json", json.dumps(report, indent=2), args.verify_only)
    print(len(names), "standard events,", len(rows), "groups,", sum(r["steps"] for r in rows), "steps")


if __name__ == "__main__":
    main()
