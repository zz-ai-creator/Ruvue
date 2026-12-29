"""Report only new strict differences against a reviewed, read-only event archive."""
import argparse
from collections import Counter
import hashlib
import json
import re
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def signature(issue):
    raw = json.dumps(issue, sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(raw.encode()).hexdigest()


def compare(archive, folder, *, pin):
    if archive["version"] != 1:
        raise ValueError("Unsupported event archive")
    proof = read(folder / "proof.json")
    if proof["pin"] != pin or proof["ledger"] != archive["ledger"]:
        raise ValueError("Unverified renderer revision or scenario ledger")
    # Each resolved path package records its verified snapshot identity.
    # A missing Cargo source is insufficient to identify a development build.
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", pin):
        raise ValueError("Expected a verified renderer digest")
    if not proof["groups"] or any(
        "ruvis" not in host["packages"] or set(host["packages"].values()) != {pin}
        for host in proof["groups"].values()
    ):
        raise ValueError("Missing or mixed renderer sources")
    counts = read(folder / "counts.json")
    rows = {(row["group"], row["case"]): row for row in counts.values()}
    if not rows or len(rows) != len(counts):
        raise ValueError("Missing or duplicate scenario")
    if {f.name for f in folder.glob("*-report.json")} != {g + "-report.json" for g, _ in rows}:
        raise ValueError("Reports do not match the scenario ledger")
    known = Counter()
    for item in archive["cases"]:
        key = item["group"], item["case"]
        if key not in rows:
            raise ValueError(f"Missing regression case {key}")
        if rows[key]["input"] == item["input"]:
            known.update((key, digest) for digest in item["issues"])
    added = []
    total = 0
    for group in sorted({g for g, _ in rows}):
        if Path(group).name != group:
            raise ValueError("Invalid group name")
        report = read(folder / (group + "-report.json"))
        expected = {case: row["strict"] for (g, case), row in rows.items() if g == group}
        if set(report["cases"]) != set(expected) or report.get("failures") or report.get("incomplete"):
            raise ValueError(f"Incomplete report for {group}")
        if Counter(issue[0] for issue in report["issues"]) != Counter(expected):
            raise ValueError(f"Incorrect difference counts for {group}")
        for issue in report["issues"]:
            total += 1
            key = (group, issue[0]), signature(issue)
            if known[key]:
                known[key] -= 1
            else:
                added.append({"group": group, "issue": issue})
    return dict(cases=len(rows), strict=total, retained=total - len(added), new=added)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    baseline = read(Path(__file__).resolve().parents[1] / "ci-baseline.json")
    result = compare(read(args.archive), args.folder, pin=baseline["renderer"])
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return int(bool(result["new"]))


if __name__ == "__main__":
    raise SystemExit(main())
