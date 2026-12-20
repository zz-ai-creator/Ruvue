"""Exercise generated hosts at and above the worker queue capacity."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def check(folder, engine, source, steps):
    entry = folder / "Pressure.rv"
    scenario = folder / "steps.json"
    entry.write_text(source, encoding="utf-8")
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run(
        [sys.argv[1], "test", entry, "--engine", engine, "--scenario", scenario, "--json"],
        capture_output=True, encoding="utf-8", timeout=300,
    )
    data = json.loads(result.stdout)
    assert result.returncode == 0 and data["ok"], data.get("diagnostics")
    print(engine, steps[-1], flush=True)


with tempfile.TemporaryDirectory() as temp:
    folder = Path(temp)
    for engine in ("quickjs", "v8"):
        check(folder, engine, """
<template><window width="320px" height="240px">
  <text>layouts {{ count }}</text>
  <div v-for="row in rows" :key="row.id" class="box" @layout="measure"/>
</window></template>
<script setup lang="js">
const count=ref(0)
const rows=ref(Array.from({length:1025},(_,i)=>({id:String(i)})))
function measure(box){count.value++}
</script>
<style>.box { height:1px; flex-shrink:0; }</style>
""", [{"advanceMs":40},{"assertVisible":"layouts 1025"}])
    keys = ",".join(f'"k{i}"' for i in range(1024))
    check(folder, "native", """
<template><window width="320px" height="240px">
  <button @click="start()">Start</button>
  <text>frames {{ count }}</text>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State { count:i32 }
impl State {
    fn start(&mut self,tasks:&mut Tasks<Self>) {
        for key in [KEYS] {
            tasks.after_frame(key,|s|s.count+=1).unwrap();
        }
    }
}
</script>
""".replace("KEYS",keys), [{"click":"Start"},{"advanceMs":40},{"assertVisible":"frames 1024"}])
