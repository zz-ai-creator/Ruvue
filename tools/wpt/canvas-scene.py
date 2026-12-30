"""Measure Ruvis CPU drawing, sync and Scene.render in isolated processes."""
import json
import os
from pathlib import Path
from statistics import median
import sys
import tempfile

import psutil


def measure(exe, width, mode):
    env = dict(os.environ, CANVAS_WIDTH=str(width), CANVAS_MODE=mode)
    # Direct invocation of a Cargo test artifact needs Cargo's manifest
    # context so Ruvis can locate and verify the profile ICU data.
    env["CARGO_MANIFEST_DIR"] = str(Path(__file__).resolve().parents[2] / "vendor/ruvis/crates/ruvis")
    peak = 0
    with tempfile.TemporaryFile() as log:
        p = psutil.Popen([exe, "canvas_scene_benchmark", "--ignored", "--nocapture"],
                         env=env, stdout=log, stderr=-2)
        try:
            for _ in range(12000):
                if p.poll() is not None:
                    break
                try:
                    mem = p.memory_info()
                    peak = max(peak, getattr(mem, "peak_wset", mem.rss))
                    p.wait(timeout=0.01)
                except psutil.NoSuchProcess:
                    break
                except psutil.TimeoutExpired:
                    pass
        finally:
            if p.poll() is None:
                p.kill()
            p.wait()
        log.seek(0)
        raw = log.read().decode("utf8", "replace")
    rows = [list(map(int, line.split()[1:])) for line in raw.splitlines() if line.startswith("SCENE ")]
    if p.returncode or len(rows) != 11 or not peak:
        raise RuntimeError(raw[-1500:])
    fields = ["draw_ns", "sync_ns", "render_ns", "frame_ns", "snapshots", "snapshot_bytes", "row_bytes"]
    return dict(zip(fields, map(median, zip(*rows)), strict=True), peak_bytes=peak, samples=rows)


if __name__ == "__main__":
    binary, output = sys.argv[1:]
    results = {}
    for w in (1920, 2560, 3840):
        for case in ("local", "corners", "scaled", "clear", "full"):
            row = measure(binary, w, case)
            results[f"{w}-{case}"] = row
            print(w, case, row["frame_ns"], row["snapshots"], row["row_bytes"], flush=True)
            Path(output).write_text(json.dumps(results, indent=2), encoding="utf8")
