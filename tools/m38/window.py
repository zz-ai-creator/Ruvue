"""Compare one Rust component host with/without the internal scene interval."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops

if not __debug__:
    raise RuntimeError("Projection assertions must be enabled")

cli = Path(sys.argv[1]).resolve()
here = Path(__file__).resolve().parent
out = Path("target/m38-window").resolve()
out.mkdir(parents=True, exist_ok=True)
inputs = json.loads((here / "window.json").read_text())
for dy in [25.5, 24, -24, 1000000, -1000000]:
    inputs.append({"wheel":{"at":[30,80],"deltaY":dy}})
wire = json.loads(subprocess.check_output([cli,"emit",here/"Window.rv","--json"]))["view"]
wire["mode"] = "inspect"

def measure(host, env, scale, steps, *, view=None):
    command = json.dumps({"command":"measure","theme":"light","scale":scale})
    result = subprocess.run([host,command],env=dict(env,RUVUE_TRACE="1",RUVUE_VIEW_WATCH="1"),
                            input=json.dumps(wire if view is None else view)+"\n"+json.dumps(steps)+"\n",
                            capture_output=True,encoding="utf8",timeout=180)
    assert not result.returncode, result.stderr[-900:]
    samples = json.loads(result.stdout.splitlines()[1])
    assert len(samples)==len(steps)
    return samples

def prime_font_rasterization():
    # Separate processes with unrelated input. No list state or reference
    # screenshots are shared with either measured host.
    work = out / "alphabet"
    work.mkdir(parents=True, exist_ok=True)
    source = work / "Text.rv"
    alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"
    buttons = "".join(f'<button style="{style}">{alphabet}</button>'
                      for style in ("", "font-family:Calibri"))
    source.write_text('<template><window width="680px" height="100px"><div>' +
                      buttons + '</div></window></template><style>button { display:block; width:650px; height:40px; }</style>')
    for scale in (1, 1.25, 2):
        dest = out / f"alphabet-{scale}.png"
        dest.unlink(missing_ok=True)
        scenario = work / "steps.json"
        scenario.write_text(json.dumps([{"screenshot":str(dest)}]))
        subprocess.run([cli, "test", source, "--engine", "native", "--scale", str(scale),
                        "--json", "--scenario", scenario], check=True, stdout=subprocess.DEVNULL, timeout=240)
        with Image.open(dest) as shot:
            assert shot.size == (int(680*scale), int(100*scale))
            assert len(shot.getcolors(shot.width * shot.height)) > 10


def read_frame(prefix, index, scale):
    with Image.open(f"{prefix}-{index}.png") as image:
        assert image.size == (round(360*scale), round(280*scale)), (prefix, image.size)
        return image.convert("RGB")


def sweep(app, view, label, scale):
    hosts = set()
    for mode in ("full", "window"):
        env = os.environ.copy()
        env.pop("RUVUE_EXPERIMENTAL_WINDOW", None)
        env["RUVUE_TEST_ROWS"] = "100"
        if mode == "window":
            env["RUVUE_EXPERIMENTAL_WINDOW"] = "results"
        prefix = out / f"{label}{mode}-{scale}"
        def run(cmd, *args):
            proc = subprocess.run([cli,cmd,app,"--engine","native","--scale",str(scale),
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
        for step in steps:
            if "screenshot" in step:
                Path(step["screenshot"]).unlink(missing_ok=True)
        scenario = Path(f"{prefix}.json")
        scenario.write_text(json.dumps(steps))
        data = run("test","--scenario",scenario)
        assert len(data["steps"]) == len(steps)
        samples = measure(data["executable"], env, scale, inputs, view=view)
        Path(f"{prefix}-trace.json").write_text(json.dumps(samples))
        roots = [s["trace"]["sceneRowRoots"] for s in samples]
        print(mode,scale,roots,flush=True)
        assert roots == ([100]*14 if mode=="full" else [10]*9+[11]*3+[10]*2), roots
    assert len(hosts) == 1, hosts
    full, window = [out / f"{label}{mode}-{scale}" for mode in ("full", "window")]
    pairs = []
    for i in range(len(inputs)+1):
        a, b = read_frame(full, i, scale), read_frame(window, i, scale)
        diff = ImageChops.difference(a, b)
        pairs.append(dict(frame=i, bounds=diff.getbbox(), full=hashlib.sha256(a.tobytes()).hexdigest(),
                          window=hashlib.sha256(b.tobytes()).hexdigest()))
    print(label or "default", scale, [r["bounds"] for r in pairs], flush=True)
    return data, env, pairs


def diagnose(app, label, scale):
    # A fresh process for each mode. Never replace the original evidence.
    for mode in ("full", "window"):
        source = out / f"{label}{mode}-{scale}"
        prefix = out / f"repeat-{label}{mode}-{scale}"
        steps = json.loads(Path(f"{source}.json").read_bytes())
        for step in steps:
            if "screenshot" in step:
                step["screenshot"] = step["screenshot"].replace(str(source), str(prefix))
        scenario = Path(f"{prefix}.json")
        scenario.write_text(json.dumps(steps))
        options = dict(os.environ, RUVUE_TEST_ROWS="100")
        options.pop("RUVUE_EXPERIMENTAL_WINDOW", None)
        if mode == "window":
            options["RUVUE_EXPERIMENTAL_WINDOW"] = "results"
        subprocess.run([cli, "test", app, "--engine", "native", "--scale", str(scale),
                        "--json", "--scenario", scenario], env=options, capture_output=True, check=True, timeout=180)
        print("repeat", mode, scale, [ImageChops.difference(read_frame(source, i, scale),
              read_frame(prefix, i, scale)).getbbox() for i in range(len(inputs)+1)], flush=True)


profiles = {"": (here / "Window.rv", wire)}
if "--font-matrix" in sys.argv:
    assert (Path(os.environ["WINDIR"]) / "Fonts/calibri.ttf").is_file()
    prime_font_rasterization()
    folder = out / "font"
    folder.mkdir(exist_ok=True)
    app = folder / "Window.rv"
    app.write_bytes((here / "Window.rv").read_bytes())
    row = (here / "CounterRow.rv").read_text(encoding="utf8")
    assert row.count("button {") == 1
    (folder / "CounterRow.rv").write_text(row.replace("button {", 'button { font-family:"Calibri";'), encoding="utf8")
    view = json.loads(subprocess.check_output([cli, "emit", app, "--json"]))["view"]
    view["mode"] = "inspect"
    profiles["calibri-"] = (app, view)

results, failed = {}, []
assert len(inputs) == 14
for label, (app, view) in profiles.items():
    for scale in (1, 1.25, 2):
        host_data, options, pairs = sweep(app, view, label, scale)
        if not label:
            data, env = host_data, options
        results[f"{label}{scale}"] = pairs
        if any(r["bounds"] for r in pairs):
            failed.append((label, scale))
(out / "projection.json").write_text(json.dumps(results, indent=2))
for label, scale in failed:
    try:
        diagnose(profiles[label][0], label, scale)
    except Exception as exc:
        print("Could not collect repeat frames", exc, flush=True)

for n in [1000,10000,100000]:
    steps = [{"wheel":{"at":[30,80],"deltaY":10000000}},
             {"assertVisible":f"Row {n-1} value 0"}]
    samples = measure(data["executable"],dict(env,RUVUE_TEST_ROWS=str(n)),1,steps)
    roots = [s["trace"]["sceneRowRoots"] for s in samples]
    print(n, roots, flush=True)
    assert roots == [10,10]

# A click after the initial projection must stay incremental at each scale.
# Sample process counters separately from the number of mounted scene nodes.
if "--memory" in sys.argv:
    import psutil
    import threading
    reports = []
    for n in (100, 1000, 10000, 100000):
        actions = [{"wheel":{"at":[30,80],"deltaY":10000000}},
            {"assertVisible":f"Row {n-1} value 0"},
            {"click": f"Row {n-1} value 0"},
            {"assertVisible": f"Row {n-1} value 1"},
            {"wheel": {"at": [30,80], "deltaY": -10000000}},
            {"assertVisible": "Row 0 value 0"},
            {"wheel": {"at": [30,80], "deltaY": 10000000}},
            {"assertVisible": f"Row {n-1} value 1"},
        ]
        for value in range(1, 12):
            actions.extend([{"click": f"Row {n-1} value {value}"},
                            {"assertVisible": f"Row {n-1} value {value+1}"}])
        command = json.dumps({"command":"measure","theme":"light","scale":1})
        with subprocess.Popen([data["executable"], command], env=dict(env,RUVUE_TEST_ROWS=str(n),
                RUVUE_TRACE="1",RUVUE_VIEW_WATCH="1"), stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,stderr=subprocess.PIPE,encoding="utf8") as proc:
            memory = []
            stop = threading.Event()
            def observe():
                try:
                    host = psutil.Process(proc.pid)
                    while not stop.is_set():
                        info = host.memory_info()
                        memory.append((info.rss, getattr(info, "private", None)))
                        stop.wait(.01)
                except psutil.NoSuchProcess:
                    pass
            observer = threading.Thread(target=observe)
            observer.start()
            try:
                stdout,stderr = proc.communicate(json.dumps(wire)+"\n"+json.dumps(actions)+"\n",timeout=180)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.communicate()
                raise
            finally:
                stop.set()
                observer.join()
            assert proc.returncode == 0, stderr[-900:]
        frames = json.loads(stdout.splitlines()[1])
        assert len(frames) == len(actions)
        native = frames[2]["trace"]["worker"]["native"]
        assert native["listDeltas"] == 1 and native["listSnapshots"] == 0
        assert native["rows"] == 1 and native["vmCalls"] == 0
        assert all(f["trace"]["sceneRowRoots"] == 10 for f in frames)
        clicks = [frames[2], *frames[8::2]]
        for frame in clicks:
            trace = frame["trace"]["worker"]["native"]
            assert trace["rows"] == trace["listDeltas"] == 1
            assert trace["listSnapshots"] == trace["vmCalls"] == 0
        report = dict(projectionNs=[f["trace"]["worker"]["native"]["projectionNs"] for f in clicks],
                      clicksMs=[f["ms"] for f in clicks], rows=n, samples=len(memory), peakRSS=max(x for x,_ in memory),
                      peakPrivate=max((v for _,v in memory if v is not None),default=None),
                      clickBytes=native["encodedBytes"], clickMs=frames[2]["ms"])
        print(report,flush=True)
        reports.append(report)
        (out / "memory.json").write_text(json.dumps(reports,indent=2))

    # Verify the public template flag independently of the comparison harness.
    fixed = out / "Window.rv"
    fixed.write_text((here / "Window.rv").read_text().replace(
        'id="results"', 'id="results" windowing="fixed"'), encoding="utf8")
    (out / "CounterRow.rv").write_bytes((here / "CounterRow.rv").read_bytes())
    public = env.copy()
    public.pop("RUVUE_EXPERIMENTAL_WINDOW", None)
    wire = json.loads(subprocess.check_output([cli, "emit", fixed, "--json"], env=public))["view"]
    wire["mode"] = "inspect"
    host = json.loads(subprocess.check_output(
        [cli, "test", fixed, "--scenario", here / "window.json", "--json"], env=public))
    assert host["ok"] and host["execution"] == "rust-view"
    focus_steps = json.loads((here / "focus.json").read_text())
    measure(host["executable"], dict(public, RUVUE_TEST_ROWS="100"), 1, focus_steps)
    frames = measure(host["executable"], dict(public, RUVUE_TEST_ROWS=str(n)), 1, actions)
    for frame in [frames[2], *frames[8::2]]:
        trace = frame["trace"]["worker"]["native"]
        assert trace["instanceVisits"] == trace["rows"] == trace["listDeltas"] == 1
        assert trace["listSnapshots"] == trace["skippedLists"] == 0
        assert frame["trace"]["sceneRowRoots"] == 10
    (out / "public-fixed.json").write_text(json.dumps(frames))

    # Exercise demand paging far beyond the size of the scalar transport.
    # A changed component at either end must survive intermediate eviction.
    million = 1_000_000
    jump = {"wheel": {"at": [30, 80], "deltaY": 99_999_999}}
    back = {"wheel": {"at": [30, 80], "deltaY": -99_999_999}}
    steps = [
        {"click": "Row 0 value 0"}, jump,
        {"assertVisible": "Row 999999 value 0"},
        {"click": "Row 999999 value 0"},
        {"assertVisible": "Row 999999 value 1"}, back,
        {"assertVisible": "Row 0 value 1"}, jump,
        {"assertVisible": "Row 999999 value 1"},
    ]
    frames = measure(host["executable"], dict(public, RUVUE_TEST_ROWS=str(million)), 1, steps)
    assert all(f["trace"]["sceneRowRoots"] == 10 for f in frames)
    for i in (0, 3):
        stats = frames[i]["trace"]["worker"]["native"]
        assert stats["instanceVisits"] == stats["rows"] == stats["listDeltas"] == 1
        assert stats["listSnapshots"] == stats["vmCalls"] == 0
    (out / "million.json").write_text(json.dumps(frames))

if "--font-matrix" in sys.argv:
    for scale in (1, 1.25, 2):
        assert results[str(scale)][0]["full"] != results[f"calibri-{scale}"][0]["full"], "Font profile ineffective"
assert not failed, ("Projection RGB differences", failed)
