"""Read the explicit Explorer 48-wheel M6 trace. Do not infer a causal link from adjacency."""
from pathlib import Path
import json
from statistics import median
import sys

for size in ("10k", "100k"):
    path = Path(sys.argv[1]) / (size + ".log")
    data = [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()
            if line.startswith("{") and "ruvue.frame" in line]
    assert data and len({f["window"] for f in data}) == 1
    assert all(f["lost"] == 0 for f in data)
    assert all(a["frame"]+1 == b["frame"] for a,b in zip(data,data[1:]))
    starts = [i for i,f in enumerate(data) if f["scrolls"]]
    assert len(starts) == 48 and all(len(data[i]["scrolls"]) == 1 for i in starts)
    batches = [data[a:b] for a,b in zip(starts, starts[1:]+[len(data)])]
    for n, name in enumerate(["shortDown", "shortUp", "longDown", "longUp"]):
        group = batches[n*12:n*12+12]
        first_sync = [next((i for i,f in enumerate(g) if f["syncs"]), None) for g in group]
        def first_change(batch):
            for i, frame in enumerate(batch):
                worker = frame.get("worker")
                if worker is None:
                    return None
                native = worker["native"]
                if native["listDeltas"] or native["listSnapshots"]:
                    return i
            return None
        print(json.dumps(dict(size=size, direction=name, scrollFrames=len(group),
            syncOnScroll=sum(g[0]["syncs"]>0 for g in group), firstSyncDistance=first_sync,
            firstListChangeDistance=[first_change(g) for g in group],
            presentMs=round(median(g[0]["ns"]["present"] for g in group)/1e6,3),
            framesToNextInputMedian=median(len(g) for g in group if g is not batches[-1]))))
