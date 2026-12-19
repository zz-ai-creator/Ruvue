"""Prepare and audit human listening notes separately from workbench UI Automation."""
import argparse
import hashlib
import json
from pathlib import Path

CASES = ("rust-native", "ts-quickjs", "js-quickjs", "ts-v8", "js-v8")
STEPS = {
    "name": "Tab to Name. Check the edit role and label. Type Ada.",
    "rejected": "Tab to Rejected. End, x, x. Review the value after both refusals.",
    "locked": "Tab to Read only. Check the label, value and read-only state.",
    "review": "Tab once. Disabled should be skipped. Check the Review button.",
    "outer": "Enter. Check Review tasks and initial focus on Confirm.",
    "wrap": "Shift+Tab, Tab. Check Back then Confirm without leaving the dialog.",
    "inner": "Enter, Tab. Check Confirm review and focus staying on Done.",
    "return": "Escape twice. Check Confirm then Review.",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def fingerprint(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inspect(folder):
    build = json.loads((folder / "build.json").read_bytes())
    lang, engine = folder.name.split("-")
    require(build["ok"] and build["engine"] == engine and build["requiresVm"] is (lang != "rust")
            and build["behavior"] == ("rust" if lang == "rust" else "mixed"), folder)
    files = {}
    for key in ("executable", "view"):
        path = Path(build[key]).resolve(strict=True)
        files[key] = dict(path=path.relative_to(folder.resolve()).as_posix(), sha256=fingerprint(path))
    return files


def prepare(root, report):
    cases = {}
    for name in CASES:
        cases[name] = dict(files=inspect(root / name), observations={
            step: dict(status="untested", heard="") for step in STEPS
        })
    data = dict(reader="", version="", language="", settings="", instructions=STEPS, cases=cases)
    with report.open("x", encoding="utf-8") as out:
        json.dump(data, out, ensure_ascii=False, indent=2)


def audit(root, report):
    data = json.loads(report.read_bytes())
    require(data["instructions"] == STEPS and set(data["cases"]) == set(CASES), "changed protocol")
    totals = dict(untested=0, partial=0, fail=0, passed=0)
    for name, case in data["cases"].items():
        require(case["files"] == inspect(root / name), f"changed host or view in {name}")
        require(set(case["observations"]) == set(STEPS), f"missing observation in {name}")
        for key, item in case["observations"].items():
            status = item["status"]
            require(status in totals, f"unknown status for {name}/{key}")
            if status != "untested":
                require(isinstance(item["heard"], str) and item["heard"].strip(),
                        f"missing listening notes for {name}/{key}")
            if status == "partial":
                require(isinstance(item.get("pending"), str) and item["pending"].strip(),
                        f"missing pending checks for {name}/{key}")
            totals[status] += 1
    if totals["passed"] or totals["fail"] or totals["partial"]:
        for key in ("reader", "version", "language", "settings"):
            require(isinstance(data[key], str) and data[key].strip(), f"missing {key}")
    return totals


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="output from check-workbench-uia.py")
    parser.add_argument("report", type=Path)
    parser.add_argument("--prepare", action="store_true", help="create an empty listening sheet")
    args = parser.parse_args()
    if args.prepare:
        prepare(args.root, args.report)
    else:
        totals = audit(args.root, args.report)
        print(json.dumps(totals))
        if totals["untested"] or totals["fail"] or totals["partial"]:
            raise SystemExit(1)
