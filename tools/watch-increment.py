"""Run the ignored watch compiler benchmark in isolated processes (see tools/wpt/README.md)."""
import json
import os
from pathlib import Path
from statistics import median
import sys
import tempfile
import time

import psutil


def measure(binary, count, alternating, style=None):
    env = dict(os.environ, RUVUE_BENCH_NODES=str(count))
    env.pop("RUVUE_BENCH_ALTERNATE", None)
    env.pop("RUVUE_BENCH_STYLE", None)
    if style:
        env["RUVUE_BENCH_STYLE"] = style
    if alternating:
        env["RUVUE_BENCH_ALTERNATE"] = "1"
    peak = 0
    deadline = time.monotonic() + 180
    with tempfile.TemporaryFile() as log:
        process = psutil.Popen(
            [binary, "watch_increment_benchmark", "--ignored", "--nocapture"],
            env=env, stdout=log, stderr=-2,
        )
        try:
            while process.poll() is None:
                if time.monotonic() > deadline:
                    raise TimeoutError((binary, count, alternating))
                try:
                    info = process.memory_info()
                    peak = max(peak, getattr(info, "peak_wset", info.rss))
                    process.wait(timeout=0.01)
                except psutil.TimeoutExpired:
                    pass
                except psutil.NoSuchProcess:
                    break
        finally:
            if process.poll() is None:
                process.kill()
            process.wait()
        log.seek(0)
        output = log.read().decode("utf8", "replace")
    rows = [list(map(int, line.split()[1:])) for line in output.splitlines() if line.startswith("BENCH2 ")]
    if process.returncode or len(rows) != 7 or peak <= 0:
        raise RuntimeError(output[-1600:])
    keys = ["compile_us", "prepare_us", "total_us", "patch_bytes", "node_encodings", "reused_paints"]
    result = dict(zip(keys, map(median, zip(*rows)), strict=True), peak_bytes=peak)
    if style:
        details = [list(map(int, line.split()[1:])) for line in output.splitlines() if line.startswith("STYLE ")]
        parses = [int(line.split()[1]) for line in output.splitlines() if line.startswith("FULL_PARSES ")]
        if len(details) != len(rows) or parses != [0] * len(rows):
            raise RuntimeError(output[-1600:])
        for sample, detail in zip(rows, details, strict=True):
            if detail[4:] != sample[2:4] or detail[3] or sample[4]:
                raise RuntimeError(f"Unexpected style update: {sample}, {detail}")
        stages = [json.loads(line[4:]) for line in output.splitlines() if line.startswith("RA9 ")]
        if len(stages) != len(rows) or any(
            not stage["reused_frontend"] or not stage["reused_tree_index"]
            or stage["shared_leaves"] != count - 2 or stage["reused_matches"] != 4
            for stage in stages
        ):
            raise RuntimeError(f"Unexpected external stylesheet invalidation: {stages}")
        for key in ("shared_leaves", "frontend_us", "styles_us", "reused_projections"):
            result[key] = median(stage[key] for stage in stages)
        names = ["reused_matches", "cascades", "computed", "comparison_key_copies"]
        result.update(zip(names, map(median, zip(*(row[:4] for row in details))), strict=True))
        result["full_paint_parses"] = max(parses)
    return result


if __name__ == "__main__":
    styles = sys.argv[1:2] == ["--styles"]
    binary, output = sys.argv[2:] if styles else sys.argv[1:]
    results = {}
    for label in (("padding", "minimum") if styles else ("repeated", "alternating")):
        for nodes in (1000, 10000):
            runs = [measure(binary, nodes, label == "alternating", label if styles else None) for _ in range(3)]
            summary = {k: median(row[k] for row in runs) for k in runs[0]}
            results[f"{label}-{nodes}"] = dict(runs=runs, median=summary)
            print(label, nodes, summary, flush=True)
    Path(output).write_text(json.dumps(results, indent=2), encoding="utf8")
