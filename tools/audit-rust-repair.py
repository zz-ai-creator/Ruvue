"""Check recorded Rust repair trials against their actual source and CLI logs."""
import argparse
import json
import math
from pathlib import Path
import runpy

task = runpy.run_path(str(Path(__file__).with_name("rust-repair-trial.py")))
digest, steps, current = task["digest"], task["STEPS"], task["START"].encode()


def require(valid, reason):
    if not valid:
        raise ValueError(reason)


def audit(root):
    trial = json.loads((root / "trial.json").read_bytes())
    env = trial["environment"]
    protocol = env.get("protocol", 1)
    require(protocol in (1, 2, 3, 4), "unknown trial protocol")
    initial = current
    if protocol < 4:
        # Match archived evidence byte for byte. This template is never run.
        initial = current.replace(b'@click="add()"', b'@click="add"').replace(
            b'@click="reset()"', b'@click="reset"')
        require(digest(initial) == "864e87eaa671fd15c86c52dcd90ead080b176b7c446a7b7dfa05799ff246d8f4",
                "changed historical template")
    attempts = trial["attempts"]
    require(env["task"] == digest(initial) and env["scenario"] == digest(json.dumps(steps).encode())
            and json.loads((root / "steps.json").read_bytes()) == steps, "changed task")
    require(trial["passed"] is True and trial["repairs"] == len(attempts)-1 > 0, "incomplete trial")
    require({p.name for p in root.iterdir() if p.is_dir() and p.name.isdigit()}
            == {str(i) for i in range(len(attempts))}, "unrecorded attempt")
    if protocol >= 3:
        cache_id = trial.get("cacheId")
        require(env.get("cache") == "empty-per-trial" and isinstance(cache_id, str)
                and len(cache_id) == 32 and all(c in "0123456789abcdef" for c in cache_id),
                "invalid cache identity")
    previous = trial["start"]
    start = cursor = trial["startTick"] if protocol >= 2 else previous
    readings = []
    for index, record in enumerate(attempts):
        folder = root / str(index)
        snapshot = (folder / "App.rv").read_bytes()
        require(record["source"] == digest(snapshot), folder)
        require(index or snapshot == initial, "modified starting task")
        require(snapshot.replace(b"\r\n", b"\n").startswith(initial.split(b"fn add(")[0]), "changed template")
        require(record["submitted"] >= previous, "clock moved backwards")
        previous = record["submitted"]
        submitted = record["submittedTick"] if protocol >= 2 else previous
        require(submitted >= cursor, "overlapping attempts")
        cursor = submitted
        times = {}
        errors = []
        ok = True
        for command in ("check", "test"):
            evidence = folder / (command + ".json")
            if not ok:
                require(command not in record and not evidence.exists(), "test after failed check")
                break
            require((folder / (command + ".log")).is_file(), "missing stderr")
            stdout = evidence.read_bytes()
            raw = json.loads(stdout)
            ok = raw["ok"] is True
            if ok or command == "test":
                require(raw.get("engine") == "native" and raw.get("requiresVm") is False
                        and raw.get("entry") == "App.rv" and raw.get("behavior") == "rust", evidence)
            if command == "check" and ok:
                require(raw.get("nativeChecked") is True, "expected a complete Rust check")
            if command == "test":
                require(raw["execution"] == "rust-view", evidence)
                actual = raw.get("steps", [])
                ok = ok and [s["action"] for s in actual] == [next(iter(s)) for s in steps] and all(
                    s["ok"] is True for s in actual)
            entry = record[command]
            require(ok == entry["passed"] and raw.get("diagnostics") == entry["diagnostics"], evidence)
            ms = times[command] = entry["ms"]
            require(type(ms) in (int, float) and math.isfinite(ms) and ms > 0, "invalid duration")
            if protocol >= 2:
                require(entry["stdout"] == digest(stdout) and
                        entry["stderr"] == digest((folder / (command + ".log")).read_bytes()),
                        "changed command output")
                require((entry["exitCode"] == 0) == (raw["ok"] is True), "inconsistent exit code")
                require(cursor <= entry["startTick"] < entry["endTick"] and
                        ms == (entry["endTick"] - entry["startTick"]) / 1e6, "invalid command timing")
                cursor = entry["endTick"]
            else:
                cursor += round(ms * 1e6)
            errors.extend({key: d.get(key) for key in ("code", "line", "column")}
                          for d in raw.get("diagnostics", []))
        if not index:
            require(not record["check"]["passed"] and any(
                d["code"] == "RV9002" and d["line"] == 12 and d["column"] for d in errors),
                "missing initial compiler error location")
        require(ok == (index == len(attempts)-1), "incorrect completion point")
        readings.append(dict(ms=times, diagnostics=errors, source=record["source"]))
    require((root / "App.rv").read_bytes() == snapshot, "changed final source")
    if protocol >= 2:
        require(trial["elapsedMs"] == (trial["endTick"] - start) / 1e6, "changed elapsed time")
    require(math.isfinite(trial["elapsedMs"]) and trial["elapsedMs"] >= (cursor-start)/1e6,
            "invalid elapsed time")
    return dict(cacheId=trial.get("cacheId"), operator=trial["operator"], environment=env, attempts=readings,
                firstCheckMs=readings[0]["ms"]["check"], repairs=trial["repairs"], elapsedMs=trial["elapsedMs"])


def compare(left, right):
    a, b = audit(left), audit(right)
    require(a["operator"] == "human" and b["operator"] == "ai", "expected human then ai, no pilots")
    require(a["environment"] == b["environment"], "incompatible trials")
    require(a["environment"].get("protocol") in (3, 4) and a["cacheId"] != b["cacheId"], "expected distinct trial caches")
    revision = a["environment"].get("rendererCommit")
    require(isinstance(revision, str) and len(revision) == 40
            and all(c in "0123456789abcdef" for c in revision), "missing renderer revision")
    return dict(human=a, ai=b)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    parser.add_argument("ai", type=Path, nargs="?")
    args = parser.parse_args()
    print(json.dumps(compare(args.trial, args.ai) if args.ai else audit(args.trial), indent=2))
