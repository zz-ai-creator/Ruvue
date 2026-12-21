"""Audit actual generated application links against the CSS gate manifest."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

MANIFEST = Path(__file__).with_name("cases.json")


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()]


def audit(folder):
    cases = json.loads(MANIFEST.read_text(encoding="utf8"))
    groups = {}
    totals = Counter()
    for timing in rows(folder / "timings.jsonl"):
        label = timing["label"]
        if label in groups or label not in cases or timing["returncode"]:
            raise ValueError(f"Invalid gate result for {label}")
        hosts = rows(folder / f"{label}.hosts.jsonl")
        by_key = {}
        for host in hosts:
            # Negative scenarios are judged by the enclosing gate.
            cache = host.get("cache") or {}
            by_key.setdefault(cache.get("key"), []).append(host)
        trace = (folder / f"{label}.rustc").read_text(encoding="utf8")
        keys = re.findall(r"^ruvue_([0-9a-f]{32}) true false$", trace, re.M)
        if len(keys) != timing["rustc"]["appLinkRequests"]:
            raise ValueError(f"Inconsistent link count for {label}")
        batch = cases[label] != "isolated"
        links = []
        for key in keys:
            matches = by_key.get(key, [])
            modes = sorted({h["execution"] for h in matches})
            mode = "+".join(modes) or "unattributed"
            totals[("batch" if batch else "isolated") + "/" + mode] += 1
            links.append(dict(key=key, execution=mode, requests=len(matches)))
        groups[label] = dict(contract=cases[label], seconds=timing["seconds"],
                             links=links, hosts=hosts)
    if groups.keys() != cases.keys():
        raise ValueError(f"Missing gates: {cases.keys() - groups.keys()}")
    return dict(groups=groups, totals=totals, links=sum(totals.values()),
                seconds=sum(g["seconds"] for g in groups.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    report = audit(args.folder)
    (args.folder / "link-inventory.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print(len(report.pop("groups")), "groups", report)
