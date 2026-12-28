"""Record Rust-only editor and list traces. --baseline expects the original editor bugs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "apps/cli/tests/fixtures/rust"


def run(cli, entry, *args, command="test"):
    result = subprocess.run([cli, command, entry, "--engine", "native", "--json", *args],
                            capture_output=True, timeout=180)
    data = json.loads(result.stdout)
    if result.returncode or not data["ok"] or data["diagnostics"]:
        raise RuntimeError(data.get("diagnostics", result.stderr[-1000:]))
    assert data["requiresVm"] is False and data["engine"] == "native"
    if command == "test":
        assert data["behavior"] == "rust"
    return data


def editors(cli, baseline):
    cases = []
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / 'steps.json'
        for folder, name in [(RUST / "row", "A"), (ROOT / "examples/rust-tasks", "Tasks"),
                             (RUST / "complex", "Controlled")]:
            upper = name == "Controlled"
            for middle in [False, True]:
                for lower in [False, True]:
                    typed = ("c" if lower else "C") if middle else ("a" if lower else "A")
                    tail = "D" if middle else ("b" if lower else "B")
                    seq = [{"click": name}]
                    if middle:
                        seq += [{"type": "AB"}, {"key": "Home"}]
                    seq += [{"type": typed}, {"type": tail}, {"key": "Control+z"}, {"key": "Control+y"}]
                    steps = [step for action in seq for step in [action, {"inspect": name}]]
                    path.write_text(json.dumps(steps), encoding="utf-8")
                    first = typed.upper() if upper else typed
                    result = first + (tail.upper() if upper else tail) + ("AB" if middle else "")
                    expected = [(first + ("AB" if middle else ""), 1), (result, 2),
                                ("AB" if middle else "", 0), (result, 2)]
                    if upper and lower and baseline:
                        expected = ([("CAB", 3), ("CABD", 4), ("CAB", 3), ("CABD", 4)] if middle
                                    else [("A", 1), ("AB", 2), ("AB", 2), ("AB", 2)])
                    for theme in ["light", "dark"]:
                        for scale in ["1", "2"]:
                            data = run(cli, folder / "App.rv", "--scenario", path,
                                       "--theme", theme, "--scale", scale)
                            trace = []
                            for e in data["steps"][1::2]:
                                assert e["semantics"]["focused"]
                                assert e["semantics"]["value"] == e["selection"]["display"]
                                trace.append((e["selection"]["display"], e["selection"]["caret"]))
                            cases.append([name, theme, scale, typed, trace])
                            assert trace[-4:] == expected, (cases[-1], expected)
    return cases


def host(cli, app):
    manifest = run(cli, app, "--scenario", app.with_name("test.json"))
    wire = run(cli, app, command="emit")["view"]
    wire["mode"] = "inspect"
    payload = json.dumps(wire, ensure_ascii=False, separators=(",", ":")).encode()
    assert len(payload) == manifest["irBytes"]
    env = dict(os.environ, RUVUE_VIEW_WATCH="1", RUVUE_TRACE="1")
    return manifest["executable"], payload, env


def probe(cli, app, timeout=120):
    executable, payload, env = host(cli, app)

    def collect(steps, *, full=False, verify=False, reorder=None, theme="light", scale=1):
        opts = json.dumps(dict(command="measure", theme=theme, scale=scale, verifyFrames=verify))
        config = dict(env, RUVUE_NATIVE_FULL=str(int(full)))
        if reorder is not None:
            config["RUVUE_NATIVE_REORDER"] = str(int(reorder))
        proc = subprocess.run([executable, opts], env=config, capture_output=True,
                              input=payload + b"\n" + json.dumps(steps).encode() + b"\n", timeout=timeout)
        if proc.returncode:
            raise RuntimeError((proc.stderr[-800:], proc.stdout[-800:]))
        _, rows, result = map(json.loads, proc.stdout.splitlines())
        assert result["done"] and len(rows) == len(steps)
        return rows

    collect.digest = hashlib.sha256(Path(executable).read_bytes()).hexdigest()
    return collect


def lifetime(cli):
    """Sample a single live process between batches, after allocations settle."""
    import psutil  # Only the optional memory experiment requires psutil.
    from threading import Timer
    exe, payload, env = host(cli, ROOT / "examples/rust-jobs/App.rv")
    opts = json.dumps(dict(command="measure", theme="light", scale=1))
    trace = []
    cycle = [{"click": "Start A"}, {"click": "Toggle first"}, {"click": "Toggle first"},
             {"advanceMs": 301}, {"assertVisible": "A ticks 0 mark 0"},
             {"click": "Convert"}, {"awaitTasks": True}, {"click": "Convert"},
             {"click": "Cancel"}, {"awaitTasks": True}, {"assertVisible": "Result cancelled"}]
    with subprocess.Popen([exe, opts], env=dict(env, RUVUE_NATIVE_FULL="0"),
                          stdout=subprocess.PIPE, stdin=subprocess.PIPE) as proc:
        process = psutil.Process(proc.pid)
        limit = Timer(180, proc.kill)
        limit.start()
        try:
            def exchange(data):
                proc.stdin.write(data + b"\n")
                proc.stdin.flush()
                return json.loads(proc.stdout.readline())

            assert "readyMs" in exchange(payload)
            for i in range(21):
                steps = cycle * 25
                assert len(exchange(json.dumps(steps).encode())) == len(steps)
                # Let the previous, larger diagnostic reply drop before sampling.
                assert len(exchange(b'[{"assertVisible":"B ticks 0 mark 0"}]')) == 1
                info = process.memory_info()
                trace.append(dict(cycles=(i+1)*25, rss=info.rss, private=getattr(info,"private",None)))
            proc.stdin.close()
            assert json.loads(proc.stdout.readline())["done"]
            assert proc.wait(timeout=5) == 0
        finally:
            limit.cancel()
            if proc.poll() is None:
                proc.kill()
    return trace


def corrections(cli):
    collect = probe(cli, RUST / "complex/App.rv")
    rows = collect([{"click": "Controlled"}, {"type": "a"}, {"type": "B"},
                    {"key": "Home"}, {"type": "c"}, {"assertVisible": "Edited CAB"}])
    counts = [r["trace"]["editorCorrections"] for r in rows]
    assert counts == [0, 1, 0, 0, 1, 0], counts
    return counts


def getter_trace(cli):
    collect = probe(cli, ROOT / "examples/rust-counter/Counter.rv")
    rows = collect([{"click": "Increment"}, {"assertVisible": "Double 2"}])
    counters = rows[0]["trace"]["worker"]["native"]
    assert counters["getters"] == 1 and counters["instanceVisits"] == 1, counters
    return counters


def compare(cli):
    # Run the same generated Rust binary with the same document and inputs.
    # Diagnostics happen after each virtual step, outside the latency runs.
    report = []
    for name in ["rust-tasks", "rust-jobs", "row", "nested", "complex", "bindings", "controlled"]:
        folder = ROOT / "examples" / name if name.startswith("rust-") else RUST / name
        collect = probe(cli, folder / "App.rv")
        steps = json.loads((folder / "test.json").read_text(encoding="utf-8"))
        if name == "rust-tasks":
            # Exercise a nontrivial selective row plan, a transient branch next to
            # the list, pseudo-class changes and two opposite structural edits.
            steps += [step for n in range(1, 11) for step in
                      [{"click": "Tasks"}, {"type": f"Item{n}"}, {"click": "Add"}]]
            steps += [{"hover": "Finish Item1"}, {"press": "Finish Item1"},
                      {"release": "Finish Item1"}, {"assertVisible": "Undo Item1"},
                      {"click": "Tasks"}, {"type": "x"}, {"key": "Backspace"},
                      {"key": "Tab"}, {"click": "Reverse"}, {"click": "Remove Item9"},
                      {"assertVisible": "1. Item10"}]
        for theme in ["light", "dark"]:
            for scale in [1, 2]:
                reference, actual = (collect(steps, full=full, verify=True, theme=theme, scale=scale)
                                     for full in (True, False))
                for i, (a, b) in enumerate(zip(reference, actual, strict=True)):
                    for field in ("elements", "events", "frame"):
                        if a[field] != b[field]:
                            raise AssertionError((name, theme, scale, i, steps[i], field,
                                                  str(a[field])[:180], str(b[field])[:180]))
                report.append([name, theme, scale, len(steps)])
    return report


def summarize(n, kind, full, group):
    return dict(tasks=n, operation=kind, full=full, count=len(group),
                median={k: statistics.median(r[k] for r in group) for k in group[0]},
                p95={k: sorted(r[k] for r in group)[(95*len(group)-1)//100]
                     for k in ["stepMs", "planMs", "workerMs"]})


def scaling_view(folder, n, numbered, permutations):
    """Keep the measured component and substitute only the setup and test actions."""
    shutil.copytree(ROOT / "examples/rust-tasks", folder)
    source = (folder / "App.rv").read_text(encoding="utf8")
    # The one-row control is disabled in the example. Exercise its no-op
    # permutation only in this synthetic benchmark.
    if n == 1:
        source = source.replace(':disabled="2 > tasks.length"', '')
    if not numbered:
        source = source.replace("{{ index + 1 }}. ", "")
    buttons = [f'<button @click="seed({n})">Seed</button>']
    for title in ("Head", "Tail", "Middle", "Swap", "Rotate", "Mix", "Restore"):
        buttons.append(f'<button @click="{title.lower()}()">{title}</button>')
    # Each size shares one compiled script and uses a different view document.
    cases = "\n".join(f"{size} => &{order}," for size, order in permutations.items())
    actions = r"""
    fn seed(&mut self, n: i32) {
        self.serial = n;
        self.tasks = (1..=n).map(|id|Task{id,title:format!("Row{id:04}"),done:false}).collect();
    }
    fn head(&mut self) { self.insert_at(0); }
    fn tail(&mut self) { self.insert_at(self.tasks.len() as i32); }
    fn insert_at(&mut self, at: i32) {
        self.serial += 1;
        self.tasks.insert(at as usize, Task{id:self.serial,title:"Extra".into(),done:false});
    }
    fn middle(&mut self) { self.tasks.remove(self.tasks.len()/2); }
    fn restore(&mut self) {
        if self.tasks.first().is_some_and(|t|t.title=="Extra") {self.tasks.remove(0);return;}
        if self.tasks.last().is_some_and(|t|t.title=="Extra") {self.tasks.pop();return;}
        let at=(self.tasks.len()+1)/2;
        let id=at as i32+1;
        self.tasks.insert(at,Task{id,title:format!("Row{id:04}"),done:false});
    }
    fn swap(&mut self) { if self.tasks.len()>1 {self.tasks.swap(0,1);} }
    fn rotate(&mut self) {self.tasks.rotate_left(1);}
    fn mix(&mut self) {
        let order:&[usize]=match self.tasks.len() {
            ORDERS
            _=>unreachable!()
        };
        let mut rows: Vec<_>=std::mem::take(&mut self.tasks).into_iter().map(Some).collect();
        self.tasks=order.iter().map(|&i|rows[i].take().unwrap()).collect();
    }
""".replace("ORDERS", cases)
    source = source.replace("    fn add(", actions + "    fn add(")
    source = source.replace('<Entry ', '<div class="strip">' + "".join(buttons) + '</div><Entry ')
    source = source.replace('<style scoped>', '<style scoped>\n.strip {display:flex;gap:1px;}')
    source = source.replace('button { padding: 7px 10px;', 'button { padding: 7px 3px;')
    assert "ORDERS" not in source and "fn mix(" in source
    app = folder / "App.rv"
    app.write_text(source, encoding="utf8")
    (folder / "test.json").write_text('[{"assertVisible":"Seed"}]')
    return app


def scaling_steps(n, permutation, verify):
    steps, names = [], []

    def add(kind, op, value):
        steps.append({op: value})
        names.append(kind)

    add("setup", "click", "Seed")
    if verify:
        add("check", "assertVisible", f"Tasks ({n})")
    for i in range(2 if verify else 10):
        add("toggle", "click", ("Undo" if i % 2 else "Finish") + " Row0001")
    add("setup", "click", "Tasks")
    for _ in range(1 if verify else 10):
        for c in "ABCDE":
            add("showDraft" if c == "A" else "typing", "type", c)
        for i in range(5):
            add("hideDraft" if i == 4 else "typing", "key", "Backspace")
    for label, restore in [("Head", "Restore"), ("Tail", "Restore"), ("Middle", "Restore")]:
        for _ in range(1 if verify else 10):
            add(label, "click", label)
            if verify:
                add("check", "assertVisible", f"Tasks ({n + (-1 if label == 'Middle' else 1)})")
            # The appended row can be outside the visible area.
            add("restore" + label, "click", restore)
    order = list(range(n))
    for op in ("Swap", "Rotate", "Reverse", "Mix"):
        for _ in range(1 if verify else 10):
            old = order[:]
            if op == "Swap":
                order[:2] = reversed(order[:2])
            elif op == "Rotate":
                order = order[1:] + order[:1]
            elif op == "Reverse":
                order.reverse()
            else:
                order = [order[i] for i in permutation]
            add(op if old != order else "noop" + op, "click", op)
            if verify:
                add("check", "assertVisible", f"First Row{order[0]+1:04}")
    return steps, names


def scaling(cli, repeat, sizes, output, paired=False):
    import random
    from collections import defaultdict
    output.mkdir(exist_ok=True, parents=True)
    orders = {}
    for n in (1, 10, 50, 100, 1000):
        orders[n] = list(range(n))
        random.Random(22).shuffle(orders[n])
    summary = []
    for n in sizes:
        for numbered in (True, False):
            tag = f"{n}-{'index' if numbered else 'plain'}"
            with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
                app = scaling_view(Path(tmp)/"tasks", n, numbered, orders)
                collect = probe(cli, app, timeout=600)
                checks, _ = scaling_steps(n, orders[n], True)
                # Compare both the upstream full projection and the downstream
                # append-only control. The full projection alone shares the renderer.
                actual = collect(checks, verify=True, reorder=True)
                for full, reorder in [(True, True), (False, False)]:
                    ref = collect(checks, full=full, verify=True, reorder=reorder)
                    for i, (a, b) in enumerate(zip(ref, actual, strict=True)):
                        for field in ("elements", "events", "frame"):
                            if a[field] != b[field]:
                                for name, f, r in [("control", full, reorder), ("candidate", False, True)]:
                                    shot = (output / f"{tag}-{i}-{name}.png").resolve()
                                    collect(checks[:i+1]+[{"screenshot":str(shot)}], full=f, reorder=r)
                                raise AssertionError((tag, i, field, checks[i], full, reorder))
                steps, labels = scaling_steps(n, orders[n], False)
                record = dict(host=collect.digest, permutation=orders[n], checks=checks,
                              verified=[{k:row[k] for k in ("elements","events","frame")}
                                        for row in actual], steps=steps, operations=labels)
                (output/f"{tag}.json").write_text(json.dumps(record),encoding="utf8")
                modes = [True, False] if paired else [True]
                samples = {mode: defaultdict(list) for mode in modes}
                for turn in range(repeat):
                    for mode in modes[::(-1 if turn % 2 else 1)]:
                        rows = collect(steps, reorder=mode)
                        suffix = "" if mode else "-control"
                        path = output / f"{tag}{suffix}-{turn}.json"
                        path.write_text(json.dumps(rows), encoding="utf8")
                        for label, row in zip(labels, rows, strict=True):
                            t = row["trace"]
                            data = {k:v for k,v in t.items() if isinstance(v,(int,float))}
                            data["stepMs"] = row["ms"]
                            data["damagePixels"] = row["pixels"]
                            data["patchBytes"] = t["worker"]["patchBytes"]
                            samples[mode][label].append(data)
                for mode in modes:
                    table = []
                    for label, data in samples[mode].items():
                        stats = dict(operation=label, count=len(data))
                        for k in data[0]:
                            vs = sorted(s[k] for s in data)
                            stats[k] = [statistics.median(vs),vs[(95*len(vs)-1)//100]]
                        table.append(stats)
                    summary.append(dict(tasks=n,numbered=numbered,checks=len(checks),
                                        reorder=mode,host=collect.digest,measurements=table))
    return summary


def list_memory(cli):
    """Sample the same process after mounting, reordering and emptying a Rust list."""
    import psutil
    import random
    from threading import Timer

    order = list(range(1000))
    random.Random(22).shuffle(order)
    report = []
    for numbered in (True, False):
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
            app = scaling_view(Path(tmp) / "tasks", 1000, numbered, {1000: order})
            source = app.read_text(encoding="utf8").replace(
                "<Entry ", '<button @click="seed(0)">Clear</button><Entry ')
            app.write_text(source, encoding="utf8")
            exe, payload, env = host(cli, app)
            opts = json.dumps(dict(command="measure", theme="light", scale=1))
            for reorder in (False, True):
                config = dict(env, RUVUE_NATIVE_FULL="0", RUVUE_NATIVE_REORDER=str(int(reorder)))
                with subprocess.Popen([exe, opts], env=config, stdout=subprocess.PIPE,
                                      stdin=subprocess.PIPE) as proc:
                    process = psutil.Process(proc.pid)
                    timer = Timer(180, proc.kill)
                    timer.start()
                    try:
                        def exchange(data):
                            proc.stdin.write(data + b"\n")
                            proc.stdin.flush()
                            return json.loads(proc.stdout.readline())

                        assert "readyMs" in exchange(payload)
                        samples = []
                        for label, steps in [
                            ("empty", []), ("mounted", [{"click": "Seed"}]),
                            ("reverse1", [{"click": "Reverse"}]),
                            ("reverse10", [{"click": "Reverse"}] * 9),
                            ("reverse20", [{"click": "Reverse"}] * 10),
                            ("cleared", [{"click": "Clear"}]),
                        ]:
                            if steps:
                                rows = exchange(json.dumps(steps).encode())
                                assert len(rows) == len(steps)
                                if reorder and label.startswith("reverse"):
                                    for row in rows:
                                        t = row["trace"]
                                        assert t["mounted"] == t["disposed"] == 0
                                        assert t["reorderedParents"] == 1
                            count = 0 if label in ("empty", "cleared") else 1000
                            check = [{"assertVisible": f"Tasks ({count})"}]
                            assert len(exchange(json.dumps(check).encode())) == 1
                            info = process.memory_info()
                            samples.append(dict(stage=label, rss=info.rss,
                                                peakRss=getattr(info, "peak_wset", None),
                                                private=getattr(info, "private", None)))
                        proc.stdin.close()
                        assert json.loads(proc.stdout.readline())["done"]
                        assert proc.wait(timeout=5) == 0
                    finally:
                        timer.cancel()
                        if proc.poll() is None:
                            proc.kill()
                report.append(dict(numbered=numbered, reorder=reorder, samples=samples,
                                   host=hashlib.sha256(Path(exe).read_bytes()).hexdigest()))
    return report


def stress_view(folder, n):
    shutil.copytree(ROOT / "examples/rust-tasks", folder)
    app = folder / "App.rv"
    original = app.read_text(encoding="utf8")
    assert original.count("tasks: vec![]") == 1
    seeded = ('tasks: (1..=' + str(n) + ').map(|id| Task { id, '
              'title: format!("Row{id:04}"), done: false }).collect()')
    app.write_text(original.replace("tasks: vec![]", seeded).replace(
        "serial: 0,", f"serial: {n},"), encoding="utf8")
    check = {"assertVisible": f"Tasks ({n})"}
    (folder / "test.json").write_text(json.dumps([check]))
    return app


def stress_actions():
    toggle = [{"click": "Finish Row0001"}, {"click": "Undo Row0001"}]
    edit = [{"click": "Tasks"}, {"type": "x"}, {"key": "Backspace"}]
    reverse = [{"click": "Reverse"}, {"assertVisible": "First Row1000"},
               {"click": "Reverse"}, {"assertVisible": "First Row0001"}]
    # Repeated edits include both creation and removal of the draft branch.
    typing = ([{"type": c} for c in "ABCDE"] + [{"key": "Backspace"}] * 5) * 10
    return toggle, edit, reverse, typing


def stress(cli, repeat):
    # Start with the same Rust task list already populated. Benchmark the
    # steady state, excluding O(n²) setup by repeated UI clicks.
    n = 1000
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as temp:
        folder = Path(temp) / "tasks"
        app = stress_view(folder, n)
        check = {"assertVisible": f"Tasks ({n})"}
        collect = probe(cli, app)
        toggle, edit, reverse, typing = stress_actions()
        verification = [check] + toggle + edit + reverse
        a, b = (collect(verification, full=m, verify=True) for m in (True, False))
        for index, (left, right) in enumerate(zip(a, b, strict=True)):
            for k in ("events", "frame", "elements"):
                assert left[k] == right[k], (index, k)
        del a, b
        samples = {(mode, k): [] for mode in (False, True) for k in ("toggle","type","reverse")}
        steps = toggle * 5 + [edit[0]] + typing + [reverse[0]] * 10 + [reverse[-1]]
        for turn in range(repeat):
            for full in (False, True)[::(-1 if turn % 2 else 1)]:
                rows = collect(steps, full=full)
                for op, group in (("toggle", rows[:10]), ("type", rows[11:111]),
                                  ("reverse", rows[-11:-1])):
                    for event in group:
                        ui = event["trace"]
                        w = ui["worker"]
                        work = w["native"]
                        if not full and op == "type":
                            assert work["rows"] == work["encodedBytes"] == ui["plannedRows"] == 0
                        if not full and op == "toggle":
                            assert work["listDeltas"] == work["rows"] == 1
                            assert ui["plannedRows"] == 6 and w["patchBytes"] < 160
                        samples[full, op].append(dict(
                            work, patchBytes=w["patchBytes"], workerMs=w["executionMs"],
                            stepMs=event["ms"], **{k: ui[k] for k in (
                                "planMs", "layoutMs", "paintMs", "planned", "plannedRows","styled")}))
        return dict(verified=len(verification),
                    measurements=[summarize(n,k,f,g) for (f,k),g in samples.items()])


def measure(cli, repeat, paired=False):
    collect = probe(cli, ROOT / "examples/rust-tasks/App.rv")
    report = []
    for n in [1, 10, 50, 100]:
        add = [step for x in range(1, n + 1) for step in
               [{"click": "Tasks"}, {"type": f"Row{x:03d}"}, {"click": "Add"}]]
        toggle = [{"click": "Finish Row001"}, {"click": "Undo Row001"}] * 5
        editing = [{"click": "Tasks"}] + [{"type": s} for s in "ABCDEFGHIJ"]
        steps = add + [{"assertVisible": f"Tasks ({n})"}] + toggle + [{"assertVisible": "Finish Row001"}]
        steps += editing + [{"assertVisible": "Draft ABCDEFGHIJ"}]
        samples = {"toggle": [], "type": []}
        if n > 1:
            samples["reverse"] = []
            steps += [{"click": "Reverse"}] * 10 + [{"assertVisible": "First Row001"}]
        modes = [False, True] if paired else [False]
        groups = {mode: {key: [] for key in samples} for mode in modes}
        for turn in range(repeat):
            for full in modes[::(-1 if turn % 2 else 1)]:
                rows = collect(steps, full=full)
                start = len(add)
                sets = {"toggle": rows[start+1:start+11], "type": rows[start+13:start+23]}
                if n > 1:
                    sets["reverse"] = rows[-11:-1]
                for kind, events in sets.items():
                    for e in events:
                        trace = e["trace"]
                        w = trace["worker"]
                        native = w["native"]
                        assert native["instanceVisits"] and native["settlements"]
                        if paired and not full and kind == "type":
                            assert not native["rows"] and not native["encodedBytes"], native
                            assert not trace["plannedRows"], trace
                        if paired and not full and kind == "toggle" and n >= 10:
                            assert native["listDeltas"] == native["rows"] == 1, native
                            assert trace["plannedRows"] == 6 and w["patchBytes"] < 160, trace
                        groups[full][kind].append(dict(
                            native, planned=trace["planned"], styled=trace["styled"],
                            plannedRows=trace.get("plannedRows", 0), partial=trace.get("partialSyncs", 0),
                            editorCorrections=trace.get("editorCorrections", 0),
                            patchBytes=w["patchBytes"], patchEntries=w["patchEntries"],
                            planMs=trace["planMs"], stepMs=e["ms"], workerMs=w["executionMs"]))
        for full, samples in groups.items():
            for kind, group in samples.items():
                report.append(summarize(n, kind, full, group))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--stress", action="store_true",
                        help="Run only the paired 1000-row high-frequency edit scenario")
    parser.add_argument("--lifetime", action="store_true",
                        help="Sample repeated unmounts and task cancellation (requires psutil)")
    parser.add_argument("--compare", action="store_true",
                        help="Compare full and incremental frames and measure both paths")
    parser.add_argument("--scaling", action="store_true", help="Profile list edits and permutations")
    parser.add_argument("--list-memory", action="store_true", help="Sample the thousand-row host with psutil")
    parser.add_argument("--paired-order", action="store_true",
                        help="Alternate native reorder with the same binary's append-only path")
    parser.add_argument("--sizes", type=int, choices=[1,10,50,100,1000], nargs="+",
                        default=[1,10,50,100,1000])
    parser.add_argument("--output",type=Path, default=ROOT/"target/m22/scaling")
    options = parser.parse_args()
    if options.repeat < 1 or options.compare and options.baseline:
        parser.error("Use a positive repeat count and a current host for --compare")
    binary = options.cli.resolve()
    (ROOT / "target").mkdir(exist_ok=True)
    if options.paired_order and not options.scaling:
        parser.error("--paired-order requires --scaling")
    if options.list_memory:
        if options.baseline or options.compare or options.stress or options.lifetime or options.scaling:
            parser.error("--list-memory is a separate run")
        print(json.dumps(list_memory(binary), indent=2))
        raise SystemExit(0)
    if options.scaling:
        if options.baseline or options.compare or options.stress or options.lifetime:
            parser.error("--scaling is a separate run")
        print(json.dumps(scaling(binary, options.repeat, options.sizes, options.output, options.paired_order), indent=2))
        raise SystemExit(0)
    if options.lifetime:
        if options.baseline or options.compare or options.stress:
            parser.error("--lifetime is a separate run")
        print(json.dumps(lifetime(binary), indent=2))
        raise SystemExit(0)
    if options.stress:
        if options.baseline or options.compare:
            parser.error("--stress is a separate paired run")
        print(json.dumps(stress(binary, options.repeat), indent=2))
        raise SystemExit(0)
    print(json.dumps(dict(baseline=options.baseline, editors=editors(binary, options.baseline),
                          corrections=None if options.baseline else corrections(binary),
                          getter=getter_trace(binary),
                          frames=compare(binary) if options.compare else None,
                          measurements=measure(binary, options.repeat, options.compare)), indent=2))
