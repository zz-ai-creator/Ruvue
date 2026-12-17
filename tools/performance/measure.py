"""Measure a Release software preview, including the real script worker."""
import argparse
import hashlib
import json
import math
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


def run(binary):
    start = time.perf_counter()
    with subprocess.Popen([binary, '{"command":"measure"}'], stdin=subprocess.PIPE,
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
                return dict(rss=info.rss, private=getattr(info, "private", None))

            def invoke(steps):
                child.stdin.write(json.dumps(steps) + "\n")
                child.stdin.flush()
                line = child.stdout.readline()
                if not line:
                    raise RuntimeError(f"Preview failed on {steps[0]}")
                samples = json.loads(line)
                if len(samples) != len(steps):
                    raise ValueError("Incomplete sample sequence")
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
            down = [{"wheel": {"at": [400, 300], "deltaY": d}} for d in [32]*82+[8]]
            up = [{"wheel": {"at": [400, 300], "deltaY": d}} for d in [-8]+[-32]*82]
            phase("scroll", down + up)
            invoke([{"focus": "Search"}])
            phase("edit", [{"type": "a"}]*100)
            invoke([{"assertValue": {"label": "Search", "value": "a"*100}}])
            phase("batch", [step for _ in range(50) for step in (
                {"click": "Row 001"}, {"assertVisible": "Item 001"},
                {"click": "Item 001"}, {"assertVisible": "Row 001"})], 2)
            invoke(down)
            invoke([{"assertBounds": {"label": "Row 100", "y": 568}}])
            phase("blocked", [{"clickAndScroll": "Row 100", "deltaY": -8}])
            if ready["blocked"]["median"] < 95:
                raise ValueError("Blocking handler did not run")
            invoke([{"assertBounds": {"label": "Item 100", "y": 576}}, {"focus": "Search"}])
            phase("recovery", [{"type": "x"}])
            invoke([{"assertValue": {"label": "Search", "value": "a"*100+"x"}}])
            child.stdin.close()
            if child.wait(timeout=10):
                raise RuntimeError("Worker failed at shutdown")
            return ready
        finally:
            timeout.cancel()
            if child.poll() is None:
                child.kill()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True)
    parser.add_argument("--entry", type=Path, default=Path(__file__).with_name("App.ruvue"))
    parser.add_argument("--engine", choices=["quickjs", "v8"], required=True)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("Expected a positive run count")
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
    report = dict(engine=args.engine, version=1, renderer="software-preview",
                  buildAndTreeSeconds=time.perf_counter()-start, cached=result["cached"],
                  binaryBytes=binary.stat().st_size,
                  sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                  runs=[run(binary) for _ in range(args.runs)])
    if hashlib.sha256(binary.read_bytes()).hexdigest() != report["sha256"]:
        raise RuntimeError("Binary changed during measurement")
    runs = report["runs"]
    report["summary"] = {
        metric: statistics.median(row[metric] for row in runs)
        for metric in ("launchMs", "readyMs")
    }
    report["summary"]["idleRssBytes"] = statistics.median(row["idle"]["rss"] for row in runs)
    report["summary"]["nativeScrollMs"] = statistics.median(
        row["blocked"]["samples"][0]["nativeScrollMs"] for row in runs)
    for phase in ("remount", "scroll", "edit", "batch", "blocked", "recovery"):
        report["summary"][phase] = {
            metric: statistics.median(row[phase][metric] for row in runs)
            for metric in ("median", "p95", "overBudget")
        }
    args.out.parent.mkdir(exist_ok=True, parents=True)
    args.out.write_text(json.dumps(report, indent=2)+"\n", encoding="utf8")
    print(json.dumps(report["summary"], indent=2))


if __name__ == "__main__":
    main()
