"""Compare clipped and complete collection in the same Rust preview process image."""
import argparse
from collections import defaultdict
import hashlib
import json
import os
import random
from pathlib import Path
import runpy
import shutil
import statistics
import subprocess
import tempfile
from threading import Timer

import psutil


ROOT = Path(__file__).resolve().parents[1]
UPDATES = runpy.run_path(str(ROOT / "tools/check-rust-updates.py"))
HOST = UPDATES["host"]
VIEWPORT = ROOT / "apps/cli/tests/fixtures/rust/viewport"
MODES = {"full": ("0", "0"), "paint": ("1", "0"), "prune": ("1", "1")}


def sample(host, mode, steps, *, verify=False, theme="light", scale=1, width=360, reloads=0):
    exe, payload, env = host
    paint, prune = MODES[mode]
    config = dict(env, RUVUE_NATIVE_FULL="0", RUVUE_NATIVE_REORDER="1",
                  RUVUE_NATIVE_PAINT_ONLY=paint, RUVUE_NATIVE_PRUNE=prune,
                  RUVUE_NATIVE_SCROLL_NAVIGATION="0")
    opts = dict(command="measure", theme=theme, scale=scale, width=width, verifyFrames=verify)
    with subprocess.Popen([exe, json.dumps(opts)], env=config, stdout=subprocess.PIPE,
                          stdin=subprocess.PIPE) as proc:
        watch = Timer(300, proc.kill)
        watch.start()
        try:
            def exchange(line):
                proc.stdin.write(line + b"\n")
                proc.stdin.flush()
                return json.loads(proc.stdout.readline())

            metrics = psutil.Process(proc.pid)
            ready = exchange(payload)
            first = metrics.memory_info()
            rows = exchange(json.dumps(steps).encode())
            end = metrics.memory_info()
            cycles = []
            for _ in range(reloads):
                cycle = []
                for assertion in ("assertVisible", "assertHidden"):
                    action = [{"click": "Toggle rows"}, {assertion: "Row 1"}]
                    trace = exchange(json.dumps(action).encode())[0]["trace"]
                    mem = metrics.memory_info()
                    cycle.append(dict(mounted=trace["mounted"], disposed=trace["disposed"],
                                      rss=mem.rss, private=getattr(mem, "private", None)))
                cycles.append(cycle)
            proc.stdin.close()
            assert json.loads(proc.stdout.readline())["done"]
            assert proc.wait(timeout=5) == 0 and len(rows) == len(steps)
        finally:
            watch.cancel()
            if proc.poll() is None:
                proc.kill()
    return dict(options=opts, mode=mode, startup=ready, rows=rows, reloads=cycles,
                initialRss=first.rss, finalRss=end.rss,
                initialPrivate=getattr(first, "private", None),
                finalPrivate=getattr(end, "private", None),
                peakRss=getattr(end, "peak_wset", None))


def percentiles(values):
    ordered = sorted(values)
    return [statistics.median(ordered), ordered[(95 * len(ordered) - 1) // 100]]


def check(host, path, steps, cases, frozen):
    # Keep diagnostic snapshots outside timing. Width is in logical pixels.
    for theme, scale, width in cases:
        reference = None
        if frozen is not None:
            original = sample(frozen, "full", steps, verify=True, theme=theme, scale=scale, width=width)
            original["host"] = hashlib.sha256(Path(frozen[0]).read_bytes()).hexdigest()
            (path / f"{theme}-{scale}-{width}-frozen.json").write_text(json.dumps(original), encoding="utf8")
            reference = original["rows"]
        for mode in MODES:
            data = sample(host, mode, steps, verify=True, theme=theme, scale=scale, width=width)
            rows = data["rows"]
            stem = f"{theme}-{scale}-{width}-{mode}"
            (path / (stem + ".json")).write_text(json.dumps(data), encoding="utf8")
            if reference is None:
                reference = rows
            for i, (old, new) in enumerate(zip(reference, rows, strict=True)):
                for field in ("frame", "events", "elements", "pixels"):
                    if old[field] != new[field]:
                        raise AssertionError((path, stem, i, field))
                if mode != "prune":
                    assert new["trace"]["culledRoots"] == 0


def measure(host, path, ops, repeat, width, modes):
    groups = defaultdict(lambda: defaultdict(list))
    steps = [step for _, step in ops]
    (path / "sequence.json").write_text(json.dumps(ops), encoding="utf8")
    for turn in range(repeat):
        for mode in modes[::(-1 if turn % 2 else 1)]:
            data = sample(host, mode, steps, width=width)
            (path / f"timing-{turn}-{mode}.json").write_text(json.dumps(data), encoding="utf8")
            groups[mode, "startup"]["readyMs"].append(data["startup"]["readyMs"])
            for key in ("initialRss", "initialPrivate", "finalRss", "finalPrivate", "peakRss"):
                if data[key] is not None:
                    groups[mode, "startup"][key].append(data[key])
            for (op, _), row in zip(ops, data["rows"], strict=True):
                t = row["trace"]
                if op == "hover":
                    assert row["pixels"] > 0
                    assert (t["collected"], t["layoutPasses"]) == (
                        (4 * 1000 + 7, 1) if mode == "full" else (0, 0))
                if op == "scroll":
                    assert t["mounted"] == t["disposed"] == 0 and row["pixels"] > 0
                    assert (t["culledRoots"] > 0) == (mode == "prune")
                if op == "toggle":
                    assert t["plannedRows"] == 6 and t["worker"]["native"]["rows"] == 1
                if op == "type":
                    work = t["worker"]["native"]
                    assert t["plannedRows"] == work["rows"] == work["encodedBytes"] == 0
                if op == "reverse":
                    assert t["mounted"] == t["disposed"] == 0 and t["reorderedParents"] == 1
                stats = groups[mode, op]
                stats["stepMs"].append(row["ms"])
                for key in ("collected", "culledRoots", "layoutPasses", "shapeCalls",
                            "metricMisses", "collectMs", "computeMs", "layoutMs", "paintMs", "syncMs"):
                    stats[key].append(t[key])
    return dict(host=hashlib.sha256(Path(host[0]).read_bytes()).hexdigest(),
                results=[dict(mode=m, operation=k, count=len(next(iter(g.values()))),
                              **{field: percentiles(v) for field, v in g.items()})
                         for (m, k), g in groups.items()])


def baseline(args, app):
    if args.frozen is None:
        return None
    current = os.environ.get("RUVIS_PATH")
    try:
        os.environ["RUVIS_PATH"] = str(args.frozen_ruvis.resolve())
        return HOST(args.frozen.resolve(), app)
    finally:
        if current is None:
            os.environ.pop("RUVIS_PATH", None)
        else:
            os.environ["RUVIS_PATH"] = current


def measure_small(cli, path, repeat):
    # Both arms keep the native reorder algorithm. Only the invalidation and
    # collection switches change. Reuse the original fixtures and trajectories.
    orders = {}
    for n in (1, 10, 50, 100, 1000):
        orders[n] = list(range(n))
        random.Random(22).shuffle(orders[n])
    for n in (1, 10, 50, 100):
        for numbered in (True, False):
            with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
                app = UPDATES["scaling_view"](Path(tmp) / "tasks", n, numbered, orders)
                tag = path / f"{n}-{'index' if numbered else 'plain'}"
                tag.mkdir(exist_ok=True)
                host = HOST(cli, app)
                steps, _ = UPDATES["scaling_steps"](n, orders[n], True)
                check(host, tag, steps, [("light", 1, 440)], None)
                steps, labels = UPDATES["scaling_steps"](n, orders[n], False)
                ops = list(zip(labels, steps, strict=True))
                results = measure(host, tag, ops, repeat, 440, ["full", "prune"])
                (tag / "results.json").write_text(json.dumps(results, indent=2), encoding="utf8")


def measure_clear(cli, path, repeat):
    # Measure the live process before and after actual removal, separate from
    # scrolling. The host stays alive until both memory samples have been read.
    for n in (1000, 10000):
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
            folder = Path(tmp) / "fixture"
            shutil.copytree(VIEWPORT, folder)
            app = folder / "App.rv"
            source = app.read_text(encoding="utf8").replace("1..=1000", f"1..={n}")
            source = source.replace("Update first", "Toggle rows").replace(
                "s.items[0].revision += 1;", "if s.items.is_empty() { *s = init(); } else { s.items.clear(); }")
            app.write_text(source, encoding="utf8")
            steps = [{"assertVisible": "Row 1"}, {"click": "Toggle rows"}, {"assertHidden": "Row 1"}]
            (folder / "test.json").write_text(json.dumps(steps[:1]), encoding="utf8")
            host = HOST(cli, app)
            data = sample(host, "prune", steps, reloads=repeat)
            data["host"] = hashlib.sha256(Path(host[0]).read_bytes()).hexdigest()
            (path / f"{n}.json").write_text(json.dumps(data, indent=2), encoding="utf8")
            assert data["rows"][1]["trace"]["disposed"] == 4 * n
            for mounted, cleared in data["reloads"]:
                assert (mounted["mounted"], mounted["disposed"]) == (4 * n, 0)
                assert (cleared["mounted"], cleared["disposed"]) == (0, 4 * n)


def run_size(cli, size, path, repeat, args):
    path.mkdir(exist_ok=True, parents=True)
    if size == "small":
        return measure_small(cli, path, repeat)
    if size == "clear":
        return measure_clear(cli, path, repeat)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        folder = Path(tmp) / "fixture"
        if size == "tasks":
            app = UPDATES["stress_view"](folder, 1000)
            host = HOST(cli, app)
            toggle, edit, reverse, typing = UPDATES["stress_actions"]()
            steps = [{"assertVisible": "Tasks (1000)"}] + toggle + edit + reverse
            check(host, path, steps, [("light", 1, 440)], baseline(args, app))
            ops = ([("toggle", a) for a in toggle * 5] + [("focus", edit[0])] +
                   [("type", a) for a in typing] + [("reverse", reverse[0])] * 10 +
                   [("check", reverse[-1])])
            width = 440
        else:
            shutil.copytree(VIEWPORT, folder)
            app = folder / "App.rv"
            test = folder / "test.json"
            # Keep hover within one stacking context for paint-only measurements.
            app.write_text(app.read_text(encoding="utf8").replace(
                ".top { height:", ".top { opacity: 0.9; height:"), encoding="utf8")
            if size == "10000":
                app.write_text(app.read_text(encoding="utf8").replace("1..=1000", "1..=10000"),
                               encoding="utf8")
                test.write_text(test.read_text(encoding="utf8").replace(
                    "Row 1000", "Row 10000").replace("Row 990", "Row 9990"), encoding="utf8")
            host = HOST(cli, app)
            steps = json.loads(test.read_bytes())
            cases = [("light", 1, 360)]
            if size == "1000":
                cases += [("light", 1.25, 312), ("dark", 2, 440)]
            check(host, path, steps, cases, baseline(args, app))
            moves = [1, 23, 24, 480, 999999, -1, -23, -999999]
            ops = [("scroll", {"wheel": {"at": [80, 120], "deltaY": dy}}) for dy in moves * 4]
            width = 360
        if args.verify_only:
            return
        if size == "1000":
            hover = [("hover", {"hover": label}) for label in ("Update first", "Row 1")]
            ops = hover * 10 + ops
        modes = list(MODES) if size != "10000" else ["paint", "prune"]
        results = measure(host, path, ops, repeat, width, modes)
        results["steps"] = steps
        (path / "results.json").write_text(json.dumps(results, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--output", type=Path, default=ROOT / "target/m22/viewport")
    parser.add_argument("--sizes", choices=("1000", "10000", "tasks", "small", "clear"), nargs="+",
                        default=["1000", "10000", "tasks"])
    parser.add_argument("--frozen", type=Path, help="Frozen M22.8 CLI for independent frame checks")
    parser.add_argument("--frozen-ruvis", type=Path, help="Matching M22.8 Ruvis checkout")
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    if (args.frozen is None) != (args.frozen_ruvis is None):
        parser.error("Supply the frozen CLI and Ruvis together")
    if args.repeat < 1:
        parser.error("Expected a positive repeat count")
    if (args.verify_only or args.frozen) and {"small", "clear"}.intersection(args.sizes):
        parser.error("Run small and clear separately from frozen or verification-only checks")
    (ROOT / "target").mkdir(exist_ok=True)
    for size in args.sizes:
        run_size(args.cli.resolve(), size, args.output / size, args.repeat, args)
        print(size, "verified" if args.verify_only else "verified and measured", flush=True)
