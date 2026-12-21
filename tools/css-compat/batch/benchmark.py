"""Alternate identical individual and grouped workloads, recording actual rustc units."""
import argparse
import json
from pathlib import Path
from statistics import median
import subprocess as sp
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from gate_metrics import ROOT, rust_trace


def evidence(report):
    if report["status"] != "passed" or not report["inputs"]:
        raise ValueError("Missing passing workload")
    return {k: report[k] for k in ("revision", "dirty", "lock", "cli", "platform", "renderer",
                                   "engine", "chrome", "inputs", "steps")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--out", type=Path, default=ROOT / "target/css-batch")
    parser.add_argument("--case", action="append")
    parser.add_argument("--engine", choices=("v8", "quickjs"), default="v8")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="comparison-", dir=out))
    print(folder, flush=True)
    env, units = rust_trace(folder)
    args_ = [sys.executable, HERE / "run.py", args.cli.resolve(), "--browser", args.browser.resolve(),
             "--engine", args.engine, "--out", out]
    for case in args.case or []:
        args_ += ["--case", case]
    rows = []
    summary = folder / "timings.json"
    baseline = None
    for trial in range(4):
        for mode in (("individual", "batch") if trial % 2 == 0 else ("batch", "individual")):
            units.write_bytes(b"")
            start = time.monotonic()
            result = sp.run([*args_, *(["--individual"] if mode == "individual" else [])],
                            env=env, text=True, encoding="utf8", stdout=sp.PIPE, check=True)
            elapsed = time.monotonic() - start
            path = Path(result.stdout.splitlines()[0]) / "report.json"
            report = json.loads(path.read_bytes())
            current = evidence(report)
            if baseline is None:
                baseline = current
            if current != baseline or report["mode"] != mode:
                delta = [k for k in current["inputs"] if current["inputs"][k] != baseline["inputs"].get(k)]
                raise RuntimeError(f"Non-equivalent comparison {path}: {delta}")
            compiled = [s for s in units.read_text().splitlines() if s.endswith(" false")]
            row = dict(mode=mode, trial=trial, report=str(path), units=compiled,
                       seconds=elapsed, reference=report["referenceSeconds"],
                       prepare=report.get("prepareSeconds"), replay=report.get("replaySeconds"))
            rows.append(row)
            print(trial, mode, round(elapsed, 3), "s", len(compiled), "rustc units", flush=True)
            summary.write_text(json.dumps(rows, indent=2), encoding="utf8")
            if trial and (compiled or any(not h.get("cache", h)["cargoFresh"] for h in report["hosts"])):
                raise RuntimeError("Unexpected compilation during warm trial")
    times = {m: median(row["seconds"] for row in rows if row["mode"] == m and row["trial"])
             for m in ("individual", "batch")}
    summary.write_text(json.dumps(dict(runs=rows, median=times, cases=len(baseline["inputs"]),
                                        steps=baseline["steps"]), indent=2), encoding="utf8")
    print(times)


if __name__ == "__main__":
    main()
