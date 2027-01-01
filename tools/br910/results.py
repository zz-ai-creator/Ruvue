import json

from config import profiles, root

keys = ["vis", "rt", "html", "core", "button"]


def read(p):
    return [
        json.loads(s) for s in (root / p / "samples.jsonl").read_text().splitlines()
    ]


def summarize(x):
    link = [ms for name, ms in x["calls"] if name == "link"]
    rust = [ms for name, ms in x["calls"] if name != "link"]
    c = x["cache"]
    return {
        "wall": round(sum(x["ms"].values()), 2),
        "prep": x["ms"].get("prepare", 0),
        "compile_sum": round(sum(rust), 2),
        "link_sum": round(sum(link), 2),
        "rustc": len(rust),
        "links": len(link),
        "hits": c.get("cache_hits"),
        "miss": c.get("cache_misses"),
        "target": round(x["after"][1] / 2**20, 2),
        "cache": round(x["cache_bytes"] / 2**20, 2),
        "total": round((x["after"][1] + x["cache_bytes"]) / 2**20, 2),
        "changed": round(x["changed"][1] / 2**20, 2),
    }


def collect(p):
    raw = read(p)
    parts = {}
    for x in raw:
        k = x["key"]
        if k in keys:
            k += "_" + x["action"]
        parts[k] = summarize(x)
    return parts


def show():
    for p in profiles:
        if not (root / p / "samples.jsonl").exists():
            continue
        a = collect(p)
        for key, d in a.items():
            print(
                p,
                key,
                *[
                    d[k]
                    for k in [
                        "wall",
                        "compile_sum",
                        "link_sum",
                        "hits",
                        "miss",
                        "target",
                        "cache",
                        "total",
                    ]
                ],
            )


if __name__ == "__main__":
    show()
