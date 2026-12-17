"""Measure a Release software preview, including the real script worker."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import time
import threading

import psutil


def summary(samples):
    times = sorted(s["ms"] for s in samples)
    return dict(n=len(times), median=statistics.median(times),
                p95=times[math.ceil(.95 * len(times))-1],
                overBudget=sum(t > 1000 / 60 for t in times),
                samples=samples)


def run(binary, *, rows=100, changed=100, trace=False, stall_probe=False):
    env = os.environ.copy()
    env.pop("RUVUE_TRACE", None)
    if trace:
        env["RUVUE_TRACE"] = "1"
    start = time.perf_counter()
    with subprocess.Popen([Path(binary).resolve(), '{"command":"measure"}'],
                          env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, encoding="utf8") as child:
        timeout = threading.Timer(300, child.kill)
        timeout.start()
        try:
            ready = json.loads(child.stdout.readline())
            ready["launchMs"] = (time.perf_counter() - start) * 1000
            if ready["debug"]:
                raise ValueError("Expected a Release build")
            process = psutil.Process(child.pid)

            def memory():
                info = process.memory_info()
                # Windows exposes the process high-water mark for commit charge.
                # Other platforms may only have phase-boundary RSS samples.
                return dict(rss=info.rss, private=getattr(info, "private", None),
                            peakPrivate=getattr(info, "peak_pagefile", None),
                            peakRss=getattr(info, "peak_wset", None))

            def invoke(steps):
                child.stdin.write(json.dumps(steps) + "\n")
                child.stdin.flush()
                line = child.stdout.readline()
                if not line:
                    raise RuntimeError(f"Preview failed on {steps[0]}")
                samples = json.loads(line)
                if len(samples) != len(steps):
                    raise ValueError("Incomplete sample sequence")
                if any(("trace" in s) != trace or (trace and not isinstance(s["trace"], dict))
                       for s in samples):
                    raise RuntimeError("Unexpected tracing mode")
                return samples

            def phase(name, steps, stride=1):
                process.cpu_percent()
                samples = invoke(steps)[::stride]
                cpu = process.cpu_percent()
                if any(s["pixels"] == 0 for s in samples):
                    raise ValueError(f"{name} did not repaint")
                ready[name] = dict(**summary(samples), cpuPercent=cpu, **memory())

            invoke([{"assertVisible": "Row 001"}])
            process.cpu_percent()
            time.sleep(1)
            ready["idle"] = dict(cpuPercent=process.cpu_percent(), **memory())
            phase("remount", ["remount"] * 3)
            full_steps = rows - 18
            down = [{"wheel": {"at": [400, 300], "deltaY": d}} for d in [32]*full_steps+[8]]
            up = [{"wheel": {"at": [400, 300], "deltaY": d}} for d in [-8]+[-32]*full_steps]
            phase("scroll", down + up)
            invoke([{"focus": "Search"}])
            phase("edit", [{"type": "a"}]*100)
            invoke([{"assertValue": {"label": "Search", "value": "a"*100}}])
            phase("batch", [step for _ in range(50) for step in (
                {"click": "Row 001"}, {"assertVisible": "Item 001"},
                {"click": "Item 001"}, {"assertVisible": "Row 001"})], 2)
            if changed < rows:
                # Exercise the update boundary outside the measured batch.
                invoke([{"click": "Row 001"}])
                offset = max(0, (changed - 1) * 32)
                if offset:
                    invoke([{"wheel": {"at": [400, 300], "deltaY": offset}}])
                invoke([{"assertVisible": f"Item {changed:03}"},
                        {"assertVisible": f"Row {changed + 1:03}"}])
                if offset:
                    invoke([{"wheel": {"at": [400, 300], "deltaY": -offset}}])
                invoke([{"click": "Item 001"}, {"assertVisible": "Row 001"}])
            invoke(down)
            invoke([{"assertBounds": {"label": f"Row {rows}", "y": 568}}])
            action = {"clickAndScroll": f"Row {rows}", "deltaY": -8}
            if stall_probe:
                action["waitForWorker"] = True
            phase("blocked", [action])
            if stall_probe and ready["blocked"]["samples"][0].get("workerStalled") is not True:
                raise ValueError("Worker stall was not confirmed during the scroll")
            if ready["blocked"]["median"] < 95:
                raise ValueError("Blocking handler did not run")
            invoke([{"assertBounds": {"label": f"Item {rows}", "y": 576}}, {"focus": "Search"}])
            phase("recovery", [{"type": "x"}])
            invoke([{"assertValue": {"label": "Search", "value": "a"*100+"x"}}])
            ready["finalMemory"] = memory()
            child.stdin.close()
            if child.wait(timeout=10):
                raise RuntimeError("Worker failed at shutdown")
            return ready
        finally:
            timeout.cancel()
            if child.poll() is None:
                child.kill()


def build_preview(args):
    start = time.perf_counter()
    cmd = [args.cli, "tree", args.entry, "--backend", "ruvis", "--engine", args.engine,
           "--release", "--json"]
    build = subprocess.run(cmd, stdout=subprocess.PIPE, encoding="utf8", timeout=1800)
    result = json.loads(build.stdout)
    if build.returncode or not result["ok"] or result["engine"] != args.engine:
        raise RuntimeError(result.get("diagnostics"))
    if (result["width"], result["height"]) != (800, 600):
        raise ValueError("Expected 800 x 600")
    binary = Path(result["executable"])
    return binary, dict(buildAndTreeSeconds=time.perf_counter()-start, cached=result["cached"])


PHASES = ("remount", "scroll", "edit", "batch", "blocked", "recovery")
TARGETS = {"scroll": 5, "edit": 5, "batch": 12}


def optional_median(values):
    values = list(values)
    return None if None in values else statistics.median(values)


def trace_medians(samples):
    """Preserve overlapping intervals as separate measurements."""
    return {
        key: trace_medians([item[key] for item in samples]) if isinstance(value, dict)
        else statistics.median(item[key] for item in samples)
        for key, value in samples[0].items()
    }


def summarize(runs):
    result = {metric: statistics.median(r[metric] for r in runs)
              for metric in ("launchMs", "readyMs")}
    for key, field in (("idleRssBytes", "rss"), ("idlePrivateBytes", "private"),
                       ("idleCpuPercent", "cpuPercent")):
        result[key] = optional_median(r["idle"][field] for r in runs)
    for key, field in (("peakPrivateBytes", "peakPrivate"), ("peakRssBytes", "peakRss")):
        result[key] = optional_median(r["finalMemory"][field] for r in runs)
    result["nativeScrollMs"] = statistics.median(
        r["blocked"]["samples"][0]["nativeScrollMs"] for r in runs)
    for phase in PHASES:
        values = [r[phase] for r in runs]
        stats = {key: statistics.median(row[key] for row in values)
                 for key in ("median", "p95", "cpuPercent", "overBudget")}
        stats["totalOverBudget"] = sum(row["overBudget"] for row in values)
        stats["totalSamples"] = sum(row["n"] for row in values)
        stats["medianPixels"] = statistics.median(
            sample["pixels"] for row in values for sample in row["samples"])
        if "trace" in values[0]["samples"][0]:
            stats["traceMedian"] = trace_medians([
                trace_medians([sample["trace"] for sample in row["samples"]]) for row in values
            ])
        result[phase] = stats
    return result


def compare(baseline, candidate, library):
    budgets = {key: dict(targetMs=limit, met=candidate[key]["p95"] <= limit)
               for key, limit in TARGETS.items()} if library else {}
    metrics = {key: (baseline[key], candidate[key])
               for key in ("readyMs", "launchMs", "idleRssBytes")}
    for phase in (*TARGETS, "remount"):
        for metric in ("median", "p95"):
            metrics[f"{phase}.{metric}"] = (baseline[phase][metric], candidate[phase][metric])
    changes = {key: (new / old - 1) * 100 for key, (old, new) in metrics.items() if old}
    return dict(budgets=budgets, changesPercent=changes,
                review=[key for key, value in changes.items() if value > 5])


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--cli", help="Build a Release preview from --entry")
    source.add_argument("--candidate", type=Path, help="Prebuilt Release preview")
    parser.add_argument("--baseline", type=Path, help="Alternate with a prebuilt baseline")
    parser.add_argument("--entry", type=Path, default=Path(__file__).with_name("App.ruvue"))
    parser.add_argument("--engine", choices=["quickjs", "v8"], required=True)
    parser.add_argument("--workload", choices=["base", "fluent"])
    parser.add_argument("--runs", type=int, help="Fresh processes per binary")
    parser.add_argument("--rows", type=int, choices=[100, 1000], default=100)
    parser.add_argument("--changed", type=int, choices=[1, 10, 100], default=100,
                        help="Number of rows updated in the supplied fixture")
    parser.add_argument("--trace", action="store_true", help="Require per-step traces")
    parser.add_argument("--stall-probe", action="store_true", help="Wait for worker execution")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.baseline and (args.trace or args.stall_probe or not args.workload):
        parser.error("Paired runs require --workload and exclude diagnostic probes")
    default_runs = 1 if args.trace or args.stall_probe else 3
    count = args.runs if args.runs is not None else (5 if args.baseline else default_runs)
    if count < 1:
        parser.error("Expected a positive run count")

    binary, build = build_preview(args) if args.cli else (args.candidate, {})
    paths = {"candidate": binary}
    if args.baseline:
        paths["baseline"] = args.baseline
    if any(args.out.resolve() == path.resolve() for path in paths.values()):
        parser.error("Output must be separate from binaries")
    reports = {key: dict(binaryBytes=path.stat().st_size, sha256=digest(path), runs=[])
               for key, path in paths.items()}
    reports["candidate"].update(build)
    order = []
    for i in range(count):
        # Keep both members adjacent while balancing which runs first.
        for key in (paths if i % 2 else reversed(paths)):
            order.append(key)
            reports[key]["runs"].append(run(paths[key], rows=args.rows, changed=args.changed,
                                            trace=args.trace, stall_probe=args.stall_probe))
    for key, data in reports.items():
        if digest(paths[key]) != data["sha256"]:
            raise RuntimeError("Binary changed during measurement")
        data["summary"] = summarize(data["runs"])
    report = dict(engine=args.engine, version=2, renderer="software-preview",
                  harnessSha256=digest(Path(__file__)),
                  workload=args.workload, rows=args.rows, changed=args.changed,
                  trace=args.trace, stallProbe=args.stall_probe, order=order)
    if args.cli:
        report["entrySha256"] = digest(args.entry)
    if args.baseline:
        report.update(reports)
        report["comparison"] = compare(reports["baseline"]["summary"],
                                       reports["candidate"]["summary"],
                                       args.workload == "fluent" and args.rows == args.changed == 100)
        report["comparison"]["fullRunCount"] = count >= 5
        result = report["comparison"]
    else:
        report.update(reports["candidate"])
        result = report["summary"]
    args.out.parent.mkdir(exist_ok=True, parents=True)
    args.out.write_text(json.dumps(report, indent=2)+"\n", encoding="utf8")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
