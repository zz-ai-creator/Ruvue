"""Record Rust-only editor and list traces. --baseline expects the original editor bugs."""
import argparse
import json
import os
from pathlib import Path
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


def probe(cli, app):
    manifest = run(cli, app, "--scenario", app.with_name("test.json"))
    wire = run(cli, app, command="emit")["view"]
    wire["mode"] = "inspect"
    payload = json.dumps(wire, ensure_ascii=False, separators=(",", ":")).encode()
    assert len(payload) == manifest["irBytes"]
    env = dict(os.environ, RUVUE_VIEW_WATCH="1", RUVUE_TRACE="1")


    def collect(steps, *, full=False, verify=False, theme="light", scale=1):
        opts = json.dumps(dict(command="measure", theme=theme, scale=scale, verifyFrames=verify))
        proc = subprocess.run([manifest["executable"], opts],
                              env=dict(env, RUVUE_NATIVE_FULL=str(int(full))), capture_output=True,
                              input=payload + b"\n" + json.dumps(steps).encode() + b"\n", timeout=120)
        if proc.returncode:
            raise RuntimeError((proc.stderr[-800:], proc.stdout[-800:]))
        _, rows, result = map(json.loads, proc.stdout.splitlines())
        assert result["done"] and len(rows) == len(steps)
        return rows

    return collect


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
    for name in ["rust-tasks", "row", "nested", "complex", "bindings", "controlled"]:
        folder = ROOT / "examples" / name if name == "rust-tasks" else RUST / name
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
                report.append(dict(tasks=n, operation=kind, full=full, count=len(group),
                                   median={k: statistics.median(r[k] for r in group) for k in group[0]},
                                   p95={k: sorted(r[k] for r in group)[(95*len(group)-1)//100]
                                        for k in ["stepMs", "planMs", "workerMs"]}))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--compare", action="store_true",
                        help="Compare full and incremental frames and measure both paths")
    options = parser.parse_args()
    if options.repeat < 1 or options.compare and options.baseline:
        parser.error("Use a positive repeat count and a current host for --compare")
    binary = options.cli.resolve()
    print(json.dumps(dict(baseline=options.baseline, editors=editors(binary, options.baseline),
                          corrections=None if options.baseline else corrections(binary),
                          getter=getter_trace(binary),
                          frames=compare(binary) if options.compare else None,
                          measurements=measure(binary, options.repeat, options.compare)), indent=2))
