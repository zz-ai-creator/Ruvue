"""Exercise the evidence checker on copies of a completed v2, v3 or v4 pilot."""
import argparse
import json
from pathlib import Path
import runpy
import shutil
import tempfile
from unittest.mock import patch

api = runpy.run_path(str(Path(__file__).with_name("audit-rust-repair.py")))


def reject(root, change, reason):
    with tempfile.TemporaryDirectory() as tmp:
        copy = shutil.copytree(root, Path(tmp) / "pilot", ignore=shutil.ignore_patterns(".trial-cache"))
        path = copy / "trial.json"
        trial = json.loads(path.read_bytes())
        latest = trial["attempts"][-1]
        change(copy, trial, latest)
        path.write_text(json.dumps(trial), encoding="utf-8")
        try:
            api["audit"](copy)
        except ValueError as err:
            if reason not in str(err):
                raise
        else:
            raise AssertionError(f"Accepted invalid evidence: {reason}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pilot", type=Path)
    root = parser.parse_args().pilot
    trial = api["audit"](root)
    if trial["operator"] != "pilot" or trial["environment"]["protocol"] not in (2, 3, 4):
        parser.error("Expected a v2, v3 or v4 pilot")
    last = str(trial["repairs"])
    # Keep the output digest consistent to exercise the separate semantic checks.
    def raw(command, field, value):
        def edit(copy, _, latest):
            path = copy / last / (command + ".json")
            data = json.loads(path.read_bytes())
            data[field] = value
            path.write_text(json.dumps(data), encoding="utf-8")
            latest[command]["stdout"] = api["digest"](path.read_bytes())
        return edit

    cases = [
        (lambda _, t, a: t["environment"].update(protocol=5), "unknown trial protocol"),
        (lambda _, t, a: t["environment"].update(protocol=3 if t["environment"]["protocol"] == 4 else 4), "changed task"),
        (lambda _, t, a: t.update(elapsedMs=1), "changed elapsed time"),
        (lambda _, t, a: a.update(submittedTick=t["startTick"]), "overlapping attempts"),
        (lambda _, t, a: a["test"].update(ms=0), "invalid duration"),
        (lambda _, t, a: a["check"].update(ms=1.23456789), "invalid command timing"),
        (lambda _, t, a: a["test"].update(exitCode=1), "inconsistent exit code"),
        (lambda p, t, a: (p / last / "test.log").write_bytes(b"changed"), "changed command output"),
        (lambda p, t, a: a["test"].update(stdout=""), "changed command output"),
        (raw("check", "nativeChecked", False), "complete Rust check"),
        (raw("test", "behavior", "mixed"), "test.json"),
        (raw("test", "requiresVm", True), "test.json"),
        (raw("test", "steps", []), "test.json"),
    ]
    if trial["environment"]["protocol"] >= 3:
        cases.append((lambda _, t, a: t.update(cacheId=""), "invalid cache identity"))
    for change, reason in cases:
        reject(root, change, reason)
    try:
        api["compare"](root, root)
    except ValueError as err:
        if "no pilots" not in str(err):
            raise
    else:
        raise AssertionError("Pilot accepted as a participant")
    # Synthetic inputs exercise pairing only. Never change recorded operators.
    samples = iter([dict(trial, operator=role) for role in ("human", "ai")])
    compare = api["compare"]
    with patch.dict(compare.__globals__, audit=lambda _: next(samples)):
        try:
            compare(None, None)
        except ValueError as err:
            if "distinct trial caches" not in str(err):
                raise
        else:
            raise AssertionError("Shared or unverified caches accepted")
    print(f"Pilot verified, {len(cases)} invalid records and pilot pairing rejected")


if __name__ == "__main__":
    main()
