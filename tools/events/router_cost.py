"""Alternate two event_cost release builds. Each quantile is a batch average."""
import argparse
import csv
import ctypes
import os
import hashlib
import io
import json
from pathlib import Path
from statistics import median
import subprocess


def measure(executable, event, mode):
    cmd = [executable, f"--kind={event}"]
    if mode == "detached":
        cmd.extend(["--script-path", "--detached"])
    elif mode != "plain":
        cmd.append("--" + mode)
    result = subprocess.run(cmd, capture_output=True, text=True, check=True)
    if f"script_path={str(mode in ('script-path', 'detached')).lower()} nested={str(mode == 'nested').lower()}" not in result.stderr:
        raise ValueError(f"Unexpected benchmark options: {result.stderr}")
    if mode == "detached" and "detached=true" not in result.stderr:
        raise ValueError("Benchmark executable lacks detached paths")
    if mode == "checkbox" and "checkbox=true" not in result.stderr:
        raise ValueError("Benchmark executable lacks checkbox activation")
    rows = [dict((key, int(value)) for key, value in row.items())
            for row in csv.DictReader(io.StringIO(result.stdout))]
    if [(row["depth"], row["listeners"], row["batch"]) for row in rows] != [
        (depth, depth * density, 256) for depth in (1, 8, 32) for density in range(3)
    ]:
        raise ValueError("Inconsistent sample matrix")
    return rows


def pin_cpu(cpu):
    # Child benchmarks inherit the affinity mask of this short-lived harness.
    if hasattr(os, "sched_setaffinity"):
        os.sched_setaffinity(0, {cpu})
    elif os.name == "nt":
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        if cpu >= 8 * ctypes.sizeof(ctypes.c_size_t):
            raise ValueError("CPU outside current processor group")
        if not kernel.SetProcessAffinityMask(ctypes.c_void_p(-1), ctypes.c_size_t(1 << cpu)):
            raise ctypes.WinError(ctypes.get_last_error())
    else:
        raise NotImplementedError("CPU affinity unavailable")


def compare(before, after, output, runs=3, cpu=None, modes=None):
    if cpu is not None:
        pin_cpu(cpu)
    binaries = {"before": before.resolve(), "after": after.resolve()}
    report = {
        "sha256": {key: hashlib.sha256(path.read_bytes()).hexdigest() for key, path in binaries.items()},
        "cpu": cpu,
        "samples": {},
        "medians": {},
    }
    output.parent.mkdir(parents=True, exist_ok=True)
    for event in ("pointermove", "wheel", "click"):
        for mode in modes or ("plain", "nested", "script-path"):
            if mode == "checkbox" and event != "click":
                continue
            name = f"{event}/{mode}"
            samples = report["samples"][name] = []
            for trial in range(runs):
                order = ("after", "before") if trial % 2 else ("before", "after")
                samples.append({key: measure(binaries[key], event, mode) for key in order})
            summary = report["medians"][name] = {}
            for key in binaries:
                summary[key] = [
                    {field: median(run[key][i][field] for run in samples) for field in row}
                    for i, row in enumerate(samples[0][key])
                ]
            print(name, [rows[-1]["p50_ns"] for rows in summary.values()], flush=True)
            output.write_text(json.dumps(report, indent=2), encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--mode", action="append", choices=("plain", "nested", "script-path", "checkbox", "detached"))
    args = parser.parse_args()
    if args.runs < 1 or (args.cpu is not None and args.cpu < 0):
        parser.error("runs must be positive and cpu must be nonnegative")
    compare(args.before, args.after, args.output, args.runs, args.cpu, args.mode)
