"""Audit actual generated application links against the CSS gate manifest."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

from verify import digest, manifest, read_unique, validate_coverage


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()]


def audit(folder):
    timings = rows(folder / "timings.jsonl")
    grouped = any(t["label"] == "batch" for t in timings)
    if grouped:
        summary = read_unique(folder / "summary.json")
        snapshot = folder / "contracts.json"
        if digest(snapshot) != summary["contracts_sha256"]:
            raise ValueError("Changed gate manifest")
        cases = read_unique(snapshot)
        if summary["passed"] != list(cases):
            raise ValueError("Expected a complete candidate suite")
    else:
        cases = manifest()
    groups = {}
    totals = Counter()
    covered = set()
    batch_cases = {k: v for k, v in cases.items() if v != "isolated"}
    for timing in timings:
        label = timing["label"]
        contract = batch_cases if label == "batch" else cases.get(label)
        labels = set(batch_cases) if label == "batch" else {label}
        if contract is None or covered.intersection(labels) or timing["returncode"]:
            raise ValueError(f"Invalid gate result for {label}")
        covered.update(labels)
        hosts = rows(folder / f"{label}.hosts.jsonl")
        if label == "batch":
            run = Path(json.loads((folder / "batch-receipt.json").read_bytes())["directory"])
            seal = summary["batch"]
            path = run / "report.json"
            if (seal["groups"] != list(batch_cases) or str(run) != seal["directory"]
                    or digest(path) != seal["report_sha256"]):
                raise ValueError("Wrong batch evidence")
            report = read_unique(path)
            validate_coverage(report, batch_cases)
            if report["cli"] != seal["cli"] or report["releaseCli"] != summary["cli_sha256"]:
                raise ValueError("Wrong batch CLI")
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
    phases = timings + ([summary["batch"]["cli_build"]] if grouped else [])
    return dict(groups=groups, covered=len(covered), totals=totals, links=sum(totals.values()),
                units=sum(t["rustc"]["units"] for t in phases),
                seconds=sum(t["seconds"] for t in phases))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    report = audit(args.folder)
    (args.folder / "link-inventory.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print(len(report.pop("groups")), "groups", report)
