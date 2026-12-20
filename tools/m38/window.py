"""Compare one Rust component host with/without the internal scene interval."""
import json
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops

cli = Path(sys.argv[1]).resolve()
here = Path(__file__).resolve().parent
out = Path("target/m38-window").resolve()
out.mkdir(parents=True, exist_ok=True)
inputs = json.loads((here / "window.json").read_text())
for dy in [25.5, 24, -24, 1000000, -1000000]:
    inputs.append({"wheel":{"at":[30,80],"deltaY":dy}})
wire = json.loads(subprocess.check_output([cli,"emit",here/"Window.rv","--json"]))["view"]
wire["mode"] = "inspect"

def measure(host, env, scale, steps):
    command = json.dumps({"command":"measure","theme":"light","scale":scale})
    result = subprocess.run([host,command],env=dict(env,RUVUE_TRACE="1",RUVUE_VIEW_WATCH="1"),
                            input=json.dumps(wire)+"\n"+json.dumps(steps)+"\n",
                            capture_output=True,encoding="utf8",timeout=180)
    assert not result.returncode, result.stderr[-900:]
    samples = json.loads(result.stdout.splitlines()[1])
    assert len(samples)==len(steps)
    return samples

for scale in (1, 1.25, 2):
    hosts = set()
    for mode in ("full", "window"):
        env = os.environ.copy()
        env.pop("RUVUE_EXPERIMENTAL_WINDOW", None)
        env["RUVUE_TEST_ROWS"] = "100"
        if mode == "window":
            env["RUVUE_EXPERIMENTAL_WINDOW"] = "results"
        prefix = out / f"{mode}-{scale}"
        def run(cmd, *args):
            proc = subprocess.run([cli,cmd,here/"Window.rv","--engine","native","--scale",str(scale),
                                   "--json",*args],env=env,capture_output=True)
            data = json.loads(proc.stdout)
            assert proc.returncode == 0 and data["ok"], (mode, data.get("diagnostics"), data.get("steps"))
            hosts.add(data["executable"])
            return data
        info = run("tree")
        count = sum(e.get("role")=="Button" for e in info["elements"])
        assert count == 10
        steps = []
        for n, step in enumerate([None]+inputs):
            if step:
                steps.append(step)
            steps.append({"screenshot":f"{prefix}-{n}.png"})
        scenario = Path(f"{prefix}.json")
        scenario.write_text(json.dumps(steps))
        data = run("test","--scenario",scenario)
        assert len(data["steps"]) == len(steps)
        samples = measure(data["executable"],env,scale,inputs)
        Path(f"{prefix}-trace.json").write_text(json.dumps(samples))
        roots = [s["trace"]["sceneRowRoots"] for s in samples]
        print(mode,scale,roots,flush=True)
        assert roots == ([100]*14 if mode=="full" else [10]*9+[11]*3+[10]*2), roots
    diffs = []
    for i in range(len(inputs)+1):
        with Image.open(out/f"full-{scale}-{i}.png") as a, Image.open(out/f"window-{scale}-{i}.png") as b:
            diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
            diffs.append(diff.getbbox())
    print(scale, len(hosts), diffs, flush=True)
    assert len(hosts)==1 and not any(diffs)

for n in [1000,10000,100000]:
    steps = [{"wheel":{"at":[30,80],"deltaY":10000000}},
             {"assertVisible":f"Row {n-1} value 0"}]
    samples = measure(data["executable"],dict(env,RUVUE_TEST_ROWS=str(n)),1,steps)
    roots = [s["trace"]["sceneRowRoots"] for s in samples]
    print(n, roots, flush=True)
    assert roots == [10,10]
