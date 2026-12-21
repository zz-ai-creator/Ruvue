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
    # Share the runtime and Node fixture with both generated Worker engines.
    vectors = (Path(__file__).resolve().parents[1] / "crates/ruvue-runtime/tests/matrix.json").read_text()
    for engine in ("quickjs", "v8"):
        check(folder, engine, """
<template><window width="320px" height="240px">
  <button class="row" @click="verify">Verify</button><text>{{ result }}</text>
</window></template>
<script setup lang="ts">
import { document } from "ruvue/host"
const result=ref("pending")
function verify(){
  const w=document.defaultView
  for(const [init,[x,y,ox,oy],expected] of VECTORS){
    const m=new w.DOMMatrix(init).scale(x,y,1,ox,oy).flipX().flipY()
    if(![m.a,m.b,m.c,m.d,m.e,m.f].every((v,i)=>v===expected[i]))return
  }
  const r=new w.DOMRect(1.5,4,-3,-2)
  if(r.left!==-1.5||r.right!==1.5||r.top!==2||r.bottom!==4)return
  const m=new w.DOMMatrix([2,0,0,3,4,5])
  if(m.transformPoint({x:2,y:1,w:0}).x!==4)return
  try{new w.DOMMatrix().scale(0,1).inverse();return}
  catch(error){if(!(error instanceof RangeError))throw error}
  if(document.querySelector(".missing")!==null||document.querySelectorAll("button.row").length!==1)return
  try{document.querySelector("[");return}
  catch(error){if(!(error instanceof RangeError)||!error.message.includes("RUVUE-DOM-0012"))throw error}
  result.value="geometry passed"
}
</script>""".replace("VECTORS", vectors), [{"click":"Verify"},{"assertVisible":"geometry passed"}])
    for engine in ("quickjs", "v8"):
        check(folder, engine, """
<template><window width="320px" height="240px">
  <button @click="start()">Start</button><text>layouts {{ count }}</text>
  <div v-for="row in rows" :key="row.id" class="box"/>
</window></template>
<script setup lang="js">
import {document} from "ruvue/host"
const count=ref(0)
const rows=ref(Array.from({length:1025},(_,i)=>({id:String(i)})))
function start(){
  const seen=new Set()
  for(const box of document.querySelectorAll("div")){
    const observer=new document.defaultView.ResizeObserver(entries=>{
      if(entries.length!==1||entries[0].target!==box||seen.has(box))throw Error("invalid layout delivery")
      seen.add(box)
      count.value++
      observer.disconnect()
    })
    observer.observe(box)
  }
}
</script>
<style>.box { height:1px; flex-shrink:0; }</style>
""", [{"click":"Start"},{"advanceMs":40},{"assertVisible":"layouts 1025"}])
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

    # The offline host flushes on every tick. Only desktop delivery exercises
    # the burst while the first worker submission is still executing.
    entry = folder / "Timers.rv"
    for engine in ("quickjs", "v8"):
        for count in (1024, 1026, 2048):
            entry.write_text("""
<template><window title="Timer pressure" width="250px" height="100px"><text>Timers</text></window></template>
<script setup lang="js">
import {currentWindow} from "ruvue/host"
import {setTimeout,clearTimeout} from "ruvue/timers"
const seen=new Set()
function due(i){
  if(!seen.size){const end=Date.now()+100;while(Date.now()<end){}}
  if(seen.has(i))throw Error("duplicate")
  seen.add(i)
  if(seen.size===COUNT){currentWindow("close");throw Error("timer-batch-complete")}
}
setTimeout(()=>Promise.resolve().then(()=>clearTimeout(next)),100)
const next=setTimeout(()=>{throw Error("missed-checkpoint")},100)
for(let i=0;i<COUNT;i++)setTimeout(()=>due(i),100)
setTimeout(()=>{currentWindow("close");throw Error("incomplete")},2500)
</script>""".replace("COUNT",str(count)),encoding="utf-8")
            result=subprocess.run([sys.argv[1],"run",entry,"--engine",engine,"--json"],
                                  capture_output=True,encoding="utf-8",timeout=300)
            assert result.returncode==0 and "timer-batch-complete" in result.stderr, result.stdout+result.stderr
            assert "missed-checkpoint" not in result.stderr and "duplicate" not in result.stderr and "incomplete" not in result.stderr, result.stderr
            print(engine,count,"unique timer callbacks",flush=True)

    # Mixed native root and script child use the component TaskPort.
    (folder/"Child.rv").write_text("""
<template><div><button @click="run">Start</button><text>ticks {{ hits }}</text></div></template>
<script setup lang="js">
import {setTimeout,setInterval,clearInterval,clearTimeout} from "ruvue/timers"
const hits=ref(0)
function run(){
  for(let i=0;i<2048;i++)setTimeout(()=>{hits.value++},10)
  const interval=setInterval(()=>{clearInterval(interval);Promise.resolve().then(()=>clearTimeout(cancelled))},10)
  const cancelled=setTimeout(()=>{hits.value=-1},10)
}
</script>""",encoding="utf-8")
    for engine in ("quickjs","v8"):
        check(folder,engine,"""
<template><window width="320px" height="240px"><Child/></window></template>
<script lang="rust">
use crate::views::Child;
#[derive(Default)]
struct State {}
</script>""",[{"click":"Start"},{"advanceMs":40},{"assertVisible":"ticks 2048"}])
