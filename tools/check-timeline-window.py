"""Validate one-to-one desktop timeline presentations. Requires a probe build."""
import argparse
from collections import Counter
import json
import math
import os
from pathlib import Path
import subprocess


def device(frame, renderer):
    name, paths, readback = frame["gpu"]
    assert readback == 0
    if renderer == "software":
        assert name is None and paths == 0
        return "software"
    assert renderer == "gpu" and paths > 0
    assert isinstance(name, str) and name.strip()
    return name


def report(path, count, backend):
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8-sig").splitlines()]
    assert len(rows) == 2 * count + 2 and rows[0]["type"] == "start"
    assert rows[-1] == {"type": "released", "moves": count}
    moves, workers = rows[1:-1:2], rows[2:-1:2]
    renderer = device(rows[0], backend)
    for i, (move, worker) in enumerate(zip(moves, workers, strict=True)):
        assert move["type"] == "move" and worker["type"] == "worker"
        assert move["index"] == worker["index"] == i
        assert move["clip"] == min(99999, (1 + i % 100) * 1000)
        assert move["ns"] > 0 and move["submissions"] >= 1
        assert device(move, backend) == renderer
        assert worker["entries"] == 3 and worker["bytes"] < 256, worker
        for key in ("listDeltas", "listSnapshots", "vmCalls", "encodedBytes"):
            assert worker["native"][key] == 0, (key, worker)
    result = dict(renderer=renderer, count=count, startMs=rows[0]["ns"]/1e6,
                  submissions=Counter(m["submissions"] for m in moves))
    for data, keys in ((moves, ("ns", "wakeNs", "presentNs")),
                       (workers, ("queueNs", "executionNs", "transferNs", "deliveryNs"))):
        for key in keys:
            values = sorted(sample[key]/1e6 for sample in data)
            result[key.removesuffix("Ns") if key != "ns" else "inputToPresent"] = {
                f"p{p}Ms": values[math.ceil(count*p/100)-1]
                for p in ([50, 95, 99] if count >= 1000 else [50])}
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--host", type=Path)
    parser.add_argument("--moves", type=int, default=1000)
    parser.add_argument("--renderer", choices=["software", "gpu"], default="software")
    args = parser.parse_args()
    if args.host:
        with args.output.open("xb") as out, args.output.with_suffix(".stderr").open("xb") as err:
            subprocess.run([args.host.resolve(), "--desktop-probe"], stdout=out, stderr=err,
                           env=dict(os.environ, RUVUE_TIMELINE_MOVES=str(args.moves)),
                           check=True, timeout=30+args.moves*0.25)
    print(json.dumps(report(args.output, args.moves, args.renderer), indent=2))
