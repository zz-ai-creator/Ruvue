"""Exercise the evidence checker on copies of a completed v2 pilot."""
import argparse
import json
from pathlib import Path
import runpy
import shutil
import tempfile

api = runpy.run_path(str(Path(__file__).with_name("audit-rust-repair.py")))


def reject(root, change, reason):
    with tempfile.TemporaryDirectory() as tmp:
        copy = shutil.copytree(root, Path(tmp) / "pilot")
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
    if trial["operator"] != "pilot" or trial["environment"]["protocol"] != 2:
        parser.error("Expected a v2 pilot")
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
    for change, reason in cases:
        reject(root, change, reason)
    try:
        api["compare"](root, root)
    except ValueError as err:
        if "no pilots" not in str(err):
            raise
    else:
        raise AssertionError("Pilot accepted as a participant")
    print(f"Pilot verified, {len(cases)} invalid records and pilot pairing rejected")


if __name__ == "__main__":
    main()
