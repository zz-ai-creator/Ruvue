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
                cases={k: [v["behavior"], len(v["results"]), v["scenario"]] for k, v in sorted(batch["inputs"].items())})


def require(condition, message):
    if not condition:
        raise ValueError(message)


def frozen_baseline():
    def unique(pairs):
        data = dict(pairs)
        require(len(data) == len(pairs), "Duplicate CI baseline key")
        return data

    return json.loads(BASE.read_bytes(), object_pairs_hook=unique)


def check_sources(baseline, files):
    # A cheap necessary condition only. Modules, cfg and repeated runs
    # are verified from the actual passing test names by check().
    # Include Rust harnesses embedded in Python acceptance scripts.
    test_fn = re.compile(r"#\[test\]\s*(?:(?:#\[[^\n]*\]|//[^\n]*)\s*)*"
                         r"(?:pub(?:\([^)]*\))?\s+)?fn\s+(?:r#)?(\w+)")
    functions = set()
    for path in files:
        if path.suffix in (".rs", ".py"):
            functions.update(test_fn.findall(path.read_text(encoding="utf8")))
    errors = []
    stages = set(baseline["stages"])
    require(baseline["tests"], "Empty frozen test inventory")
    for name, runs in baseline["tests"].items():
        if not runs or not set(runs) <= stages:
            errors.append(f"Invalid stages for {name}: {runs}")
        if " -" in name:
            source = (ROOT / name.split(" -", 1)[0]).resolve()
            found = source.is_relative_to(ROOT) and source.is_file()
        else:
            found = name.split("::")[-1] in functions
        if not found:
            errors.append(f"Missing frozen test source: {name} {runs}")
    require(not errors, "\n".join(errors))


def check_plan(baseline, plan):
    cases = plan["cases"]
    groups = {name.split("/", 1)[0] for name in cases}
    require(set(baseline["css"]) <= groups.union(plan["isolated"]), "Missing frozen CSS group")
    require(set(baseline["groups"]) <= groups, "Missing frozen batch group")
    for name, (behavior, steps, digest) in baseline["cases"].items():
        item = cases.get(name)
        require(item and item["behavior"] == behavior and item["steps"] >= steps > 0
                and re.fullmatch("[0-9a-f]{64}", digest), f"Missing or reduced CSS plan: {name}")


def native_inventory(root):
    cases = read(root / "tools/offline-cases.json")
    rows = []
    seen = set()
    for source, scenario in cases:
        paths = [(root / name).resolve(strict=True) for name in (source, scenario)]
        require(all(p.is_relative_to(root.resolve()) for p in paths), "External native fixture")
        entry, steps_file = paths
        require(entry not in seen, f"Duplicate native entry: {source}")
        seen.add(entry)
        scripts = re.findall(r"<script\b[^>]*>", entry.read_text(encoding="utf8"), re.I)
        require(len(scripts) == 1 and re.search(r"""\slang\s*=\s*(['"])rust\1""", scripts[0]),
                f"Expected Rust component: {source}")
        steps = read(steps_file)
        require(isinstance(steps, list) and steps and all(isinstance(s, dict) and len(s)==1 for s in steps),
                f"Invalid steps: {scenario}")
        rows.append([source, scenario, steps])
    payload = json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()
    return dict(cases=len(rows), steps=sum(len(row[2]) for row in rows),
                digest=hashlib.sha256(payload).hexdigest())


def preflight():
    import subprocess

    baseline = frozen_baseline()
    native = native_inventory(ROOT)
    require(native == baseline["native"], f"Native fixture inventory changed: {native}")
    print(f"Checked {native['cases']} native cases and {native['steps']} steps")
    paths = subprocess.check_output(["git", "ls-files", "-z", "--", "apps", "crates", "examples", "tools"],
                                    cwd=ROOT).decode().split("\0")
    check_sources(baseline, (ROOT / name for name in paths if name))
    plan = subprocess.check_output([sys.executable, "tools/css-compat/batch/run.py", "--list"], cwd=ROOT)
    check_plan(baseline, json.loads(plan))
    print(f"Checked {len(baseline['tests'])} frozen names and {len(baseline['cases'])} CSS cases")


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
    require(desktop["lifecycle"] == baseline["lifecycle"] and desktop["probes"] == baseline["probes"],
            "Incomplete independent desktop probes")
    require(batch["dirty"] is False, "Dirty batch")
    require(batch["mode"] == "seal" and batch["engine"] == "native" and batch["status"] == "passed",
            "Incomplete batch")
    actual = inventory(report, suite, batch)
    stages = baseline["stages"].copy()
    if level == "L4":
        stages[-1:-1] = ["packaging", "release"]
    require(actual["stages"] == stages, "Stage inventory changed")
    reuse = False
    for row in report["stages"]:
        if row["name"] == "cli" and row["status"] == "reused":
            require(row.get("evidence") == "identical CLI artifacts in workspace", "Unverified reuse")
            rows = {s["name"]: s for s in report["stages"]}
            artifacts = rows["workspace"].get("cli_artifacts", {})
            require(len(artifacts) > 1 and artifacts == rows["cli-artifacts"].get("cli_artifacts")
                    and any(Path(p).stem == "ruvue" for p in artifacts)
                    and all(re.fullmatch("[a-f0-9]{64}", h) for h in artifacts.values()), "Wrong CLI artifacts")
            reuse = True
        else:
            require(row["status"] == "passed", f"Incomplete {row['name']}")
    for name in ("css", "groups"):
        missing = set(baseline[name]) - set(actual[name])
        require(not missing, f"Missing {name} {sorted(missing)}")
    for case, (behavior, steps, scenario) in baseline["cases"].items():
        for run in [batch, batch["generated"]]:
            data = run["inputs"][case]
            require(data["scenario"] == scenario and data["behavior"] == behavior and len(data["results"]) >= steps and
                    all(step["ok"] is True for step in data["results"]), f"Reduced batch case {case}")
    missing_tests = []
    for test, expected in baseline["tests"].items():
        runs = collections.Counter(actual["tests"].get(test, []))
        if reuse and "cli" in expected:
            runs["cli"] = min(expected.count("cli"), runs["workspace"])
        missing = collections.Counter(expected) - runs
        if missing:
            missing_tests.append(f"Missing passing test {test} {missing}")
    require(not missing_tests, "\n".join(missing_tests))
    return actual


def visual_receipts(batch, goldens):
    require(goldens["profile"] == batch["visualProfile"] == "windows-warp-v1"
            and batch["renderer"] == goldens["renderer"]
            and batch["chrome"] == goldens["chromeVersion"], "Wrong visual environment")
    require(len(goldens["cases"]) >= 5, "Missing visual references")
    for name, expected in goldens["cases"].items():
        for run in [batch, batch["generated"]]:
            record = run["inputs"][name]
            for key in ("files", "scenario", "pixels", "chrome"):
                require(record[key] and record[key] == expected[key], f"Visual drift in {name} {key}")
            require(len(record["visual"]) == expected["comparisons"] > 0, f"Incomplete regions in {name}")
    paired_pixels(batch)


def paired_pixels(batch):
    mismatches = []
    for name, record in batch["inputs"].items():
        expected = batch["generated"]["inputs"][name]["pixels"]
        frames = sum(step["action"] == "screenshot" for step in record["results"])
        require(len(expected) == frames and all(re.fullmatch(r"[0-9a-f]{64}", sha) for sha in expected.values()),
                f"Missing or invalid screenshot evidence in {name}")
        if record["pixels"] != expected:
            mismatches.append(f"IR/generated screenshot mismatch in {name}")
    require(not mismatches, "\n".join(mismatches))


if __name__ == "__main__":
    if sys.argv[1:] == ["--preflight"]:
        preflight()
        sys.exit(0)
    out = ROOT / "target"
    report = read(out / "verification/report.json")
    desktop = read(out / "css-seal/desktop.json")
    suite = desktop["suite"]
    require(suite == read(out / "css-gates/summary.json"), "Desktop suite changed")
    path = Path(suite["batch"]["directory"]) / "report.json"
    require(path.resolve().parent.parent == (out / "css-batch").resolve(), "Invalid batch directory")
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == suite["batch"]["report_sha256"], "Stale batch")
    batch = json.loads(data)
    prime = path.parent / "font-prime/alphabet.png"
    require(hashlib.sha256(prime.read_bytes()).hexdigest() == batch["fontPrime"], "Stale font prime")
    visual_receipts(batch, read(ROOT / "tools/css-compat/native-goldens.json"))
    actual = check(report, desktop, batch, frozen_baseline(), os.environ["GITHUB_SHA"], sys.argv[1])
    (out / "verification/inventory.json").write_text(json.dumps(actual, indent=2), encoding="utf8")
    (out / "verification/batch.json").write_bytes(data)
    print(f"Verified {len(actual['stages'])} stages, {len(actual['css'])} CSS groups, "
          f"{len(actual['cases'])} cases and {len(actual['tests'])} distinct passing test names")
