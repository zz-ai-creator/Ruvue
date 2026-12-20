"""Check native frame counters and summarize UIA round trips for frame.ps1."""
import csv
import json
import math
from pathlib import Path
from statistics import median

root = Path(__file__).resolve().parents[2] / "target/m40"
times = {0: [], 1: []}
for run, mode in enumerate((0, 1, 1, 0), 1):
    path = root / f"run-{run}"
    with path.with_suffix(".csv").open(encoding="utf-8-sig") as stream:
        rows = list(csv.DictReader(stream))
    assert len(rows) >= 6 and all(int(r["mode"]) == mode for r in rows)
    times[mode].extend(float(r["ms"]) for r in rows[5:])
    log = path.with_suffix(".log").read_text(encoding="utf-8-sig")
    assert "Probe value" not in log
    frames = [json.loads(line) for line in log.splitlines() if line.startswith("{")]
    if not mode:
        assert not frames
        continue
    assert len({f["window"] for f in frames}) == 1
    events = transaction = submitted = completed = 0
    inputs = []
    for number, frame in enumerate(frames, 1):
        assert frame["frame"] == number and frame["lost"] == 0
        transaction += frame["syncs"]
        assert frame["transaction"] == transaction
        inputs.extend(frame["inputs"])
        worker = frame["worker"]
        assert submitted <= worker["submittedThrough"]
        submitted = worker["submittedThrough"]
        completed += worker["count"]
        assert completed == worker["completedThrough"] <= submitted
        assert worker["native"]["vmCalls"] == 0
        if worker["events"]:
            assert inputs and worker["patchEntries"] and frame["syncs"]
            assert worker["native"]["projectionNs"] <= worker["ns"]["execution"]
            assert frame["ns"]["binding"] >= 0
            events += worker["events"]
            inputs.clear()
    assert events == len(rows)
    assert completed == submitted
    print(run, len(frames), events, transaction, sum(f["syncs"] == 0 for f in frames))
for mode, samples in times.items():
    print(mode, len(samples), median(samples), sorted(samples)[math.ceil(.95*len(samples))-1], max(samples))
