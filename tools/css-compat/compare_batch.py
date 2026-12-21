"""Check grouped fixtures against both original CLI traces, including repeated inputs."""
from collections import Counter
import argparse
import hashlib
import json
from pathlib import Path

from native_hosts import verify_actions
from verify import manifest, read_unique, validate_coverage


def digest(data):
    return hashlib.sha256(data).hexdigest()


def workload(folder, info):
    source = (folder / "App.rv").read_bytes()
    scenario = json.loads((folder / "steps.json").read_bytes())
    steps = scenario["steps"] if isinstance(scenario, dict) else scenario
    for name, expected in info["files"].items():
        if digest((folder / name).read_bytes()) != expected:
            raise ValueError(f"Changed source: {folder / name}")
    actions = [{"screenshot": True} if s.keys() == {"screenshot"} else s for s in steps]
    sheet = None
    for name in ("library.css", "modal.css"):
        if name.encode() in source and (folder / name).is_file():
            sheet = digest((folder / name).read_bytes())
    options = ("--theme", info["theme"]) if info["theme"] else ()
    return (digest(source), digest(json.dumps(actions, sort_keys=True).encode()), sheet,
            options, len(actions), actions.count({"screenshot": True}))


def compare(baseline, run, labels=None):
    contracts = {k: v for k, v in manifest().items() if v != "isolated"}
    if labels is not None:
        if not labels or len(labels) != len(set(labels)) or not set(labels) <= contracts.keys():
            raise ValueError("Invalid comparison scope")
        contracts = {label: contracts[label] for label in labels}
    report = read_unique(run / "report.json")
    validate_coverage(report, contracts)
    if report["status"] != "passed" or report["mode"] != "seal":
        raise ValueError("Expected a complete batch seal")
    names = set(report["inputs"])
    scripts = {k for k, v in report["inputs"].items() if v["behavior"] == "script"}
    if set(report["generated"]["inputs"]) != names or set(report["quickjs"]["inputs"]) != scripts:
        raise ValueError("Inconsistent engine coverage")
    grouped = {}
    for key, info in report["inputs"].items():
        group = key.partition("/")[0]
        grouped.setdefault(group, Counter())[workload(run / key, info)] += 1
        steps = json.loads((run / key / "steps.json").read_bytes())
        for suite in [report, report["generated"]] + ([report["quickjs"]] if key in scripts else []):
            verify_actions({"steps": suite["inputs"][key]["results"]}, steps)
    if set(grouped) != set(contracts):
        raise ValueError("Incomplete comparison")
    for label, actual in grouped.items():
        rows = [json.loads(line) for line in (baseline / f"{label}.hosts.jsonl").read_bytes().splitlines()]
        if any(row["mode"] not in ("required", "off") for row in rows):
            raise ValueError(f"{label}: unexpected host")
        rejected = [row for row in rows if row["returncode"]]
        if rejected:
            name = "viewport_axes/live" if label == "viewport_axes" else label
            invalid = [{"setViewport": {"width": 0, "height": 240, "scale": 1}}]
            expected = digest(json.dumps(invalid, sort_keys=True).encode())
            if (name not in report.get("rejections", [])
                    or sorted(r["mode"] for r in rejected) != ["off", "required"]
                    or any(r["scenario"] != expected or r["source"] != report["inputs"][name]["files"]["App.rv"]
                           for r in rejected)):
                raise ValueError(f"{label}: changed CLI rejection coverage")
            rows = [row for row in rows if not row["returncode"]]
        for mode in ("required", "off"):
            expected = Counter((r["source"], r["scenario"], r.get("stylesheet"),
                                tuple(r.get("options", [])), r["steps"], r["frames"])
                               for r in rows if r["mode"] == mode)
            if actual != expected:
                raise ValueError(f"{label}/{mode}: changed input, flags, stylesheet, or steps")
    return dict(groups=len(grouped), cases=len(names), scripts=len(scripts), steps=report["steps"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("run", type=Path)
    parser.add_argument("--case", action="append", help="Explicit subset of complete gate labels")
    args = parser.parse_args()
    print(compare(args.baseline, args.run, args.case))
