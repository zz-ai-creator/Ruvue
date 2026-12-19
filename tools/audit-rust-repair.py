"""Check recorded Rust repair trials against their actual source and CLI logs."""
import argparse
import json
import math
from pathlib import Path
import runpy

task = runpy.run_path(str(Path(__file__).with_name("rust-repair-trial.py")))
digest, steps, initial = task["digest"], task["STEPS"], task["START"].encode()


def require(valid, reason):
    if not valid:
        raise ValueError(reason)


def audit(root):
    trial = json.loads((root / "trial.json").read_bytes())
    env = trial["environment"]
    attempts = trial["attempts"]
    require(env["task"] == digest(initial) and env["scenario"] == digest(json.dumps(steps).encode())
            and json.loads((root / "steps.json").read_bytes()) == steps, "changed task")
    require(trial["passed"] is True and trial["repairs"] == len(attempts)-1 > 0, "incomplete trial")
    require({p.name for p in root.iterdir() if p.is_dir() and p.name.isdigit()}
            == {str(i) for i in range(len(attempts))}, "unrecorded attempt")
    previous = trial["start"]
    readings = []
    for index, record in enumerate(attempts):
        folder = root / str(index)
        snapshot = (folder / "App.rv").read_bytes()
        require(record["source"] == digest(snapshot), folder)
        require(index or snapshot == initial, "modified starting task")
        require(snapshot.replace(b"\r\n", b"\n").startswith(initial.split(b"fn add(")[0]), "changed template")
        require(record["submitted"] >= previous, "clock moved backwards")
        previous = record["submitted"]
        times = {}
        errors = []
        ok = True
        for command in ("check", "test"):
            evidence = folder / (command + ".json")
            if not ok:
                require(command not in record and not evidence.exists(), "test after failed check")
                break
            require((folder / (command + ".log")).is_file(), "missing stderr")
            raw = json.loads(evidence.read_bytes())
            ok = raw["ok"] is True
            if ok or command == "test":
                require(raw.get("engine") == "native" and raw.get("requiresVm") is False, evidence)
            if command == "test":
                require(raw["execution"] == "rust-view", evidence)
                actual = raw.get("steps", [])
                ok = ok and [s["action"] for s in actual] == [next(iter(s)) for s in steps] and all(
                    s["ok"] is True for s in actual)
            entry = record[command]
            require(ok == entry["passed"] and raw.get("diagnostics") == entry["diagnostics"], evidence)
            ms = times[command] = entry["ms"]
            require(math.isfinite(ms) and ms >= 0, "invalid duration")
            errors.extend({key: d.get(key) for key in ("code", "line", "column")}
                          for d in raw.get("diagnostics", []))
        if not index:
            require(not record["check"]["passed"] and any(
                d["code"] == "RV9002" and d["line"] == 12 and d["column"] for d in errors),
                "missing initial compiler error location")
        require(ok == (index == len(attempts)-1), "incorrect completion point")
        readings.append(dict(ms=times, diagnostics=errors, source=record["source"]))
    require((root / "App.rv").read_bytes() == snapshot, "changed final source")
    require(math.isfinite(trial["elapsedMs"]) and trial["elapsedMs"] >= (previous-trial["start"])/1e6,
            "invalid elapsed time")
    return dict(operator=trial["operator"], environment=env, attempts=readings,
                firstCheckMs=readings[0]["ms"]["check"], repairs=trial["repairs"], elapsedMs=trial["elapsedMs"])


def compare(left, right):
    a, b = audit(left), audit(right)
    require(a["operator"] == "human" and b["operator"] == "ai", "expected human then ai, no pilots")
    require(a["environment"] == b["environment"], "incompatible trials")
    return dict(human=a, ai=b)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    parser.add_argument("ai", type=Path, nargs="?")
    args = parser.parse_args()
    print(json.dumps(compare(args.trial, args.ai) if args.ai else audit(args.trial), indent=2))
