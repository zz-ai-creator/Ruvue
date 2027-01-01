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

import sys
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "target/wpt"
sys.path.insert(0, str(HERE.parent))
from offline_batch import require, run
from ruvis_snapshot import LOCAL, source_revision


def run_process(command, payload=None):
    with tempfile.TemporaryFile() as stream:
        stream.write(payload or b"")
        stream.seek(0)
        return sample(command, stream)


def sample(command, stream):
    import psutil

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
    frame = dict(data["offline"], generation=1)
    raw, peak = run_process([data["executable"], "--offline-batch"], json.dumps(frame).encode()+b"\n")
    result = json.loads(raw)["result"]
    require(result["ok"] and not result["diagnostics"], result)
    rows = json.loads(result["steps"][-1]["semantics"]["value"])
    require(len(rows) == 9 and all(len(row) == 3 for row in rows), rows)
    return dict(peakBytes=peak, samples=rows)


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
    raw, err, _ = run([args.cli, "test", HERE/"Canvas.rv", "--scenario", HERE/"canvas.json", "--json"],
                      timeout=900, env=dict(os.environ, RUVUE_CAPTURE_OFFLINE="1", RUVUE_DEV_HOST="required"))
    data = json.loads(raw)
    require(data["ok"] and data["engine"] == "native" and not err, data.get("diagnostics"))
    report["sha256"]["host"] = digest(data["executable"])
    report["canvas"] = [canvas(data) for _ in range(3)]
    (OUT / "pixels.json").write_text(json.dumps(report, indent=2), encoding="utf8")


if __name__ == "__main__":
    main()
