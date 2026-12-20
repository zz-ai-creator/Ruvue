"""Summarize an explicit replay, keeping calibration separate from accepted trials."""
import json
from pathlib import Path
import sys

from baseline import distribution, VERSIONS


def summarize(lines):
    trials = {}
    for line in lines:
        r = json.loads(line)
        if "error" in r:
            raise ValueError(f"failed {r['scenario']} trial {r['trial']}")
        if r["trial"] == -1:
            continue
        key = r["ver"], r["scenario"], r["trial"]
        trials.setdefault(key, []).append(r)
    results = {}
    for v in VERSIONS:
        idle, forward, reverse = [], [], []
        for i in range(4):
            head, *rows = trials.pop((v, "short", i))
            idle.append(head["cpu_one_core_pct"])
            if [r["delta"] for r in rows] != [6]*12 + [-6]*10:
                raise ValueError(f"incomplete replay {v} {i}")
            position = 0
            for r in rows:
                position += r["delta"]
                if position != r["target"]:
                    raise ValueError("unexpected first row")
                (forward if r["delta"] > 0 else reverse).append(r["ms"])
        results[v] = dict(idle_one_core_pct=distribution(idle), forward_ms=distribution(forward),
                          reverse_ms=distribution(reverse))
    returns = []
    for i in range(5):
        (row,) = trials.pop((VERSIONS[1], "parent", i))
        returns.append(row["return_ms"])
    results[VERSIONS[1]]["return_ms"] = distribution(returns)
    if trials:
        raise ValueError("unexpected remaining trials")
    return results


if __name__ == "__main__":
    print(json.dumps(summarize(Path(sys.argv[1]).read_bytes().splitlines()), indent=2))
