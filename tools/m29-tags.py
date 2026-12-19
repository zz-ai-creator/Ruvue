"""Run native template contracts with a local CLI and an isolated output directory."""
import json
from pathlib import Path
import subprocess
import sys

cli, output = sys.argv[1:]
root = Path(output).resolve()
root.mkdir(parents=True, exist_ok=True)
body = """
<select aria-label="Mode" v-model="mode" @change="changed">
    <option value="">First</option>
    <option disabled>Locked</option>
    <option value="b">Second</option>
</select>
<progress aria-label="Load" :value="count" :max="limit"/>
<text>Changes {{ count }}</text>
"""
rust = """
<script lang="rust">
#[derive(Default)]
struct State { mode: String, count: i32 }
impl State {
    fn changed(&mut self, value: String) {
        assert_eq!(self.mode, value);
        self.count += 1;
    }
    fn limit(&self) -> i32 { 10 }
}
</script>"""
script = """
<script setup lang="LANG">
const mode = ref("")
const count = ref(0)
const limit = ref(10)
function changed() { count.value++ }
</script>"""


def check(name, expected, **fields):
    return {"assertSemantics": {"label": name, "role": expected, **fields}}


def key(value):
    return {"key": value}


steps = [
    check("Mode", "Select", value="First", expanded=False),
    check("Load", "ProgressBar", valueNow=0, valueMax=10),
    key("Tab"), key("Enter"), check("Locked", "Option", disabled=True),
    key("ArrowDown"), check("Second", "Option", selected=True),
    {"assertVisible": "Changes 0"}, key("Escape"),
    check("Mode", "Select", value="Second", expanded=False),
    check("Load", "ProgressBar", valueNow=1, valueMax=10),
    key("End"), {"assertVisible": "Changes 1"},
    {"click": "Mode"}, {"click": "First"},
    check("Mode", "Select", value="First"),
    {"assertVisible": "Changes 2"}, key("ArrowDown"),
    check("Load", "ProgressBar", valueNow=3, valueMax=10),
]


def run(name, lang, engine, content, scenario):
    prefix = root / f"{name}-{lang}-{engine}"
    source = prefix.with_suffix(".rv")
    code = rust if lang == "rust" else script.replace("LANG", lang)
    source.write_text(f"<template><window>{content}</window></template>{code}", encoding="utf8")
    path = prefix.with_suffix(".json")
    path.write_text(json.dumps(scenario), encoding="utf8")
    cmd = [cli, "test", source, "--scenario", path, "--engine", engine, "--json"]
    result = subprocess.run(cmd, capture_output=True)
    prefix.with_suffix(".result.json").write_bytes(result.stdout)
    if result.returncode:
        raise RuntimeError(result.stderr[:500], result.stdout[:800])
    report = json.loads(result.stdout)
    assert report["ok"] and len(report["steps"]) == len(scenario)
    print(prefix.name, len(scenario), flush=True)


for lang, engine in [("rust", "native"), ("ts", "quickjs"), ("js", "quickjs"),
                     ("ts", "v8"), ("js", "v8")]:
    run("choices", lang, engine, body, steps)
