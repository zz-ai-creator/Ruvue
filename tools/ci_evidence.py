"""Compare the same-revision desktop receipts with the last sealed L3 inventory."""
import collections
import hashlib
import json
import os
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "tools/ci-baseline.json"


def read(path):
    return json.loads(path.read_bytes())


def inventory(report, suite, batch):
    tests = collections.defaultdict(list)
    for row in report["stages"]:
        for line in row.get("tests", []):
            if line.endswith(" ... ok"):
                name = re.sub(r" \(line \d+\)", "", line[5:-7].replace("\\", "/"))
                tests[name].append(row["name"])
    return dict(stages=[s["name"] for s in report["stages"]],
                tests={k: sorted(v) for k, v in sorted(tests.items())},
                css=sorted(suite["passed"]), groups=sorted(suite["batch"]["groups"]),
                cases={k: [v["behavior"], len(v["results"])] for k, v in sorted(batch["inputs"].items())},
                quickjs=sorted(batch["quickjs"]["inputs"]))


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check(report, desktop, batch, baseline, revision, level):
    require(level in ("L3", "L4") and report["level"] == level and report["requested"] == level,
            "Incorrect verification level")
    require(report["revision_verified"] is True and report["dirty"] is False, "Unverified checkout")
    for receipt in (report, desktop, batch):
        require(receipt["revision"] == revision and receipt["renderer"] == baseline["renderer"],
                "Wrong source or renderer revision")
    suite = desktop["suite"]
    require(desktop["core"] is False and suite["candidate"] and
            desktop["cli_sha256"] == suite["cli_sha256"] == batch["releaseCli"] and
            batch["cli"] == suite["batch"]["cli"], "CLI mismatch")
    require(batch["mode"] == "seal" and batch["engine"] == "v8" and batch["status"] == "passed",
            "Incomplete batch")
    actual = inventory(report, suite, batch)
    stages = baseline["stages"].copy()
    if level == "L4":
        stages[-1:-1] = ["packaging", "release"]
    require(actual["stages"] == stages, "Stage inventory changed")
    for row in report["stages"]:
        if row["name"] == "cli" and row["status"] == "reused":
            require(row.get("evidence") == "identical CLI artifacts in workspace", "Unverified reuse")
            for runs in actual["tests"].values():
                if "workspace" in runs:
                    runs.append("cli")
        else:
            require(row["status"] == "passed", f"Incomplete {row['name']}")
    for name in ("css", "groups", "quickjs"):
        missing = set(baseline[name]) - set(actual[name])
        require(not missing, f"Missing {name} {sorted(missing)}")
    for case, (behavior, steps) in baseline["cases"].items():
        for run in [batch, batch["generated"]] + ([batch["quickjs"]] if behavior == "script" else []):
            data = run["inputs"][case]
            require(data["behavior"] == behavior and len(data["results"]) >= steps and
                    all(step["ok"] is True for step in data["results"]), f"Reduced batch case {case}")
    for test, expected in baseline["tests"].items():
        missing = collections.Counter(expected) - collections.Counter(actual["tests"].get(test, []))
        require(not missing, f"Missing passing test {test} {missing}")
    return actual


if __name__ == "__main__":
    out = ROOT / "target"
    report = read(out / "verification/report.json")
    desktop = read(out / "css-seal/desktop.json")
    suite = desktop["suite"]
    require(suite == read(out / "css-gates/summary.json"), "Desktop suite changed")
    path = Path(suite["batch"]["directory"]) / "report.json"
    require(path.resolve().parent.parent == (out / "css-batch").resolve(), "Invalid batch directory")
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == suite["batch"]["report_sha256"], "Stale batch")
    actual = check(report, desktop, json.loads(data), read(BASE), os.environ["GITHUB_SHA"], sys.argv[1])
    (out / "verification/inventory.json").write_text(json.dumps(actual, indent=2), encoding="utf8")
    (out / "verification/batch.json").write_bytes(data)
    print(f"Verified {len(actual['stages'])} stages, {len(actual['css'])} CSS groups, "
          f"{len(actual['cases'])} cases and {len(actual['tests'])} distinct passing test names")
