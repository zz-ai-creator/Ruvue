"""Measure transfer boundaries. Timings exclude compilation and instrumented rounds."""
import argparse
import json
import hashlib
import os
import platform
import statistics
import subprocess
import time
import tempfile
from pathlib import Path

import psutil
from probe import capture, HERE, ROOT, OUT, require
from ruvis_snapshot import LOCAL, source_revision


def run_process(command, payload=None):
    with tempfile.TemporaryFile() as stream:
        stream.write(payload or b"")
        stream.seek(0)
        return sample(command, stream)


def sample(command, stream):
    with subprocess.Popen(command, stdin=stream, stdout=subprocess.PIPE) as child:
        proc = psutil.Process(child.pid)
        peak = 0
        try:
            deadline = time.monotonic() + 60
            while True:
                try:
                    info = proc.memory_info()
                    peak = max(peak, getattr(info, "peak_wset", info.rss))
                except psutil.NoSuchProcess:
                    pass
                try:
                    raw, _ = child.communicate(timeout=0.01)
                    break
                except subprocess.TimeoutExpired:
                    require(time.monotonic() < deadline, "benchmark timed out")
            require(child.returncode == 0, command)
            return raw, peak
        finally:
            if child.poll() is None:
                child.kill()


def surface(exe):
    raw, peak = run_process([exe])
    frames, micros, moves = map(int, raw.split())
    require(frames == 30 and moves == 0, raw)
    return dict(ms=micros / frames / 1000, peakBytes=peak, addressChanges=moves)


def canvas(data):
    frames = []
    base = data["offline"]
    script = base["view"]["script"]
    require(script.count("__MEASURE__") == 1, "missing counter switch")
    for i in range(9):
        view = dict(base["view"], script=script.replace("__MEASURE__", "count" if i == 8 else "time"))
        frames.append(json.dumps(dict(base, generation=i+1, view=view)).encode() + b"\n")
    raw, peak = run_process([data["executable"], "--offline-batch"], b"".join(frames))
    rows = []
    for line in raw.splitlines():
        result = json.loads(line)["result"]
        require(result["ok"] and not result["diagnostics"], result)
        rows.append(json.loads(result["steps"][-1]["semantics"]["value"]))
    require(len(rows) == 9 and rows[-1][2:] == [0, 6, 6], rows)
    return dict(ms=statistics.median(r[0] for r in rows[2:8])/3, peakBytes=peak, samples=rows)


def digest(path):
    with open(path, "rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("surface", type=Path)
    args = parser.parse_args()
    args.cli, args.surface = args.cli.resolve(), args.surface.resolve()
    os.chdir(ROOT)
    OUT.mkdir(parents=True, exist_ok=True)
    report = dict(platform=platform.platform(), renderer=source_revision(LOCAL),
                  memory="peak_wset" if os.name == "nt" else "sampled RSS",
                  sha256={"cli":digest(args.cli), "surface":digest(args.surface)},
                  revision=subprocess.check_output(["git","rev-parse","HEAD"], text=True).strip(),
                  dirty=bool(subprocess.check_output(["git","status","--porcelain"])),
                  surface=[surface(args.surface.resolve()) for _ in range(5)])
    for engine in ("v8", "quickjs"):
        data, _ = capture(args.cli.resolve(), engine, HERE / "Pixels.rv")
        report["sha256"][engine] = digest(data["executable"])
        report[engine] = [canvas(data) for _ in range(3)]
    for key in ("surface", "v8", "quickjs"):
        rows = report[key]
        print(key, statistics.median(r["ms"] for r in rows), "ms",
              statistics.median(r["peakBytes"] for r in rows), "bytes")
    (OUT / "pixels.json").write_text(json.dumps(report, indent=2), encoding="utf8")


if __name__ == "__main__":
    main()
