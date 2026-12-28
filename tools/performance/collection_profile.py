"""Paired Rust release measurements on the same ten-thousand-row document."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys

out = Path("target/collections-perf")
out.mkdir(parents=True, exist_ok=True)
entry = out / "Directory.rv"
source = Path("examples/host-api/Collections.rv").read_text(encoding="utf8")
entry.write_text(source.replace("<text>{{ status }}", """
    <button @click="on()">Enable</button><button @click="off()">Disable</button>
    <button @click="start()">Start</button><button @click="end()">End</button>
    <button @click="forward()">Forward</button><button @click="reverse()">Reverse</button>
    <text>{{ status }}""").replace("impl State {", """impl State {
    fn forward(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().collection(rows(false)); }
    fn reverse(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().collection(rows(true)); }
    fn on(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().profile(true); }
    fn off(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().profile(false); }
    fn start(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().collection(C::SeekIndex(0)); }
    fn end(&mut self,tasks:&mut Tasks<Self>){ tasks.host().document().get_element_by_id("rows").unwrap().collection(C::SeekIndex(9999)); }
"""), encoding="utf8")
os.environ.pop("RUVUE_TRACE",None)
built = json.loads(subprocess.check_output([sys.argv[1], "test", entry, "--release", "--scenario",
                                            "examples/host-api/collections.json", "--json"]))
assert built["ok"] and not built["requiresVm"]
samples = {}
memory = {}
def private(pid):
    if sys.platform == "win32":
        return int(subprocess.check_output([Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe", "-NoProfile", "-NonInteractive",
                    "-Command", f"(Get-Process -Id {pid}).PrivateMemorySize64"],
                    creationflags=subprocess.CREATE_NO_WINDOW))
    return None

for run in range(3):
    with subprocess.Popen([built["executable"], '{"command":"measure"}'],
                          stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding="utf8") as proc:
        ready = json.loads(proc.stdout.readline())
        assert not ready["debug"]
        def click(names):
            print(json.dumps([{"click": name} for name in names]), file=proc.stdin, flush=True)
            results = json.loads(proc.stdout.readline())
            assert len(results)==len(names)
            return [r["ms"] for r in results]
        before = private(proc.pid)
        click(["Load"])
        loaded = private(proc.pid)
        for setting in (["Enable","Disable"] if run%2 else ["Disable","Enable"]):
            click([setting]+["Start","End"]*10)
            for name,steps in [("seek",["Start","End"]*100),("replace",["Reverse","Forward"]*15)]:
                t=click(steps)
                samples[f"{run}-{setting}-{name}"]=t
                print(run,setting,name,statistics.median(t),sorted(t)[(len(t)*95-1)//100],flush=True)
        memory[run] = [before,loaded,private(proc.pid)]
        proc.stdin.close()
        assert proc.wait(timeout=20)==0
(out/"private.json").write_text(json.dumps(memory))
(out/"samples.json").write_text(json.dumps(samples))
