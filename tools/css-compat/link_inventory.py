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
    covered = set()
    batch_cases = {k: v for k, v in cases.items() if v != "isolated"}
    for timing in rows(folder / "timings.jsonl"):
        label = timing["label"]
        contract = batch_cases if label == "batch" else cases.get(label)
        labels = set(batch_cases) if label == "batch" else {label}
        if contract is None or covered.intersection(labels) or timing["returncode"]:
            raise ValueError(f"Invalid gate result for {label}")
        covered.update(labels)
        hosts = rows(folder / f"{label}.hosts.jsonl")
        if label == "batch":
            run = Path(json.loads((folder / "batch-receipt.json").read_bytes())["directory"])
            report = json.loads((run / "report.json").read_bytes())
            if report["status"] != "passed" or report["mode"] != "seal":
                raise ValueError("Missing passing batch evidence")
            for part, mode in ((report, "pooled"), (report["quickjs"], "pooled-quickjs"),
                               (report["generated"], "static-rust")):
                hosts.extend(dict(cache=h["cache"], execution=h.get("target", mode), cases=h["cases"])
                             for h in part["hosts"])
        by_key = {}
        for host in hosts:
            # Negative scenarios are judged by the enclosing gate.
            cache = host.get("cache") or {}
            by_key.setdefault(cache.get("key"), []).append(host)
        trace = (folder / f"{label}.rustc").read_text(encoding="utf8")
        keys = re.findall(r"^ruvue_([0-9a-f]{32}) true false$", trace, re.M)
        if len(keys) != timing["rustc"]["appLinkRequests"]:
            raise ValueError(f"Inconsistent link count for {label}")
        batch = contract != "isolated"
        links = []
        for key in keys:
            matches = by_key.get(key, [])
            modes = sorted({h["execution"] for h in matches})
            mode = "+".join(modes) or "unattributed"
            totals[("batch" if batch else "isolated") + "/" + mode] += 1
            links.append(dict(key=key, execution=mode, requests=len(matches)))
        groups[label] = dict(contract=contract, seconds=timing["seconds"],
                             links=links, hosts=hosts)
    if covered != cases.keys():
        raise ValueError(f"Missing gates: {cases.keys() - covered}")
    return dict(groups=groups, covered=len(covered), totals=totals, links=sum(totals.values()),
                seconds=sum(g["seconds"] for g in groups.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    report = audit(args.folder)
    (args.folder / "link-inventory.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print(len(report.pop("groups")), "groups", report)
