import collections
import json
import statistics

from lab import root


def rows(file):
    return [json.loads(line) for line in (root / file).read_text().splitlines()]


def summary(records):
    def med(seq):
        return round(statistics.median(seq), 1)

    def sizes(k):
        return [x[k][1] / 2**20 for x in records]

    calls = collections.Counter(name for x in records for name, _ in x["calls"])
    first, last = sizes("before")[0], sizes("after")[-1]
    return {
        "n": len(records),
        "wall_ms": med(sum(x["ms"].values()) for x in records),
        "phase_ms": {p: med(x["ms"][p] for x in records) for p in records[0]["ms"]},
        "rustc_sum_ms": med(
            sum(ms for name, ms in x["calls"] if name != "link") for x in records
        ),
        "link_sum_ms": med(
            sum(ms for name, ms in x["calls"] if name == "link") for x in records
        ),
        "calls": dict(calls),
        "changed_mib": med(sizes("changed")),
        "pdb_mib": med(x["changed"][0].get(".pdb", 0) / 2**20 for x in records),
        "start_mib": round(first, 2),
        "end_mib": round(last, 2),
        "net_mib": round(last - first, 2),
        "max_after_mib": round(max(sizes("after")), 2),
    }


if __name__ == "__main__":
    groups = collections.defaultdict(list)
    for x in rows("samples.jsonl"):
        if x["n"] > 0:
            groups[x["key"]].append(x)
    for key, items in groups.items():
        print(key, summary(items))
