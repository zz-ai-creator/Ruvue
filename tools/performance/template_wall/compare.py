"""Replay validated RVUI documents through two native hosts and the full planner."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

import run
import validate


def read(path):
    return json.loads(path.read_bytes())


def replay(binary, view, meta, env, folder, label, repeats, *, trace=False, audit=None):
    opts = dict(env, WALL_VIEW=str(view), WALL_WIDTH=str(meta["width"]),
                WALL_HEIGHT=str(meta["height"]), WALL_CELLS=str(meta["cells"]),
                WALL_REPEATS=str(repeats))
    if trace:
        opts["RUVUE_FRAME_TRACE"] = "1"
        opts["WALL_SNAPSHOTS"] = str(folder)
    if audit:
        opts["WALL_AUDIT"] = str(audit)
    text = run.invoke([binary], opts, folder / f"{label}.txt")
    records = validate.parse(text, repeats)
    run.write(folder / f"{label}.json", records)
    return records


def compare_surfaces(full, local, records, meta):
    hashes = {}
    for r in records:
        key = "{action}-{index}-{phase}".format(**r)
        a, b = [d / (key + ".pixels") for d in (full, local)]
        if (a.stat().st_size != meta["width"] * meta["height"] * 4
                or a.read_bytes() != b.read_bytes()):
            raise ValueError(f"incremental pixels differ from full render at {key}")
        hashes[key] = run.sha(a)
    return hashes


def verify(binaries, view, item, env, folder):
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        traces = {}
        for mode in ("before", "full", "local"):
            stage = folder / mode
            stage.mkdir()
            options = dict(env, RUVUE_FORCE_FULL_SYNC="1") if mode == "full" else env
            audit = Path(tmp) / mode
            audit.mkdir()
            rows = replay(binaries[mode], view, item["input"], options, stage, "trace", 2,
                          trace=True, audit=audit if mode != "before" else None)
            validate.compare(rows, item["states"])
            if any(r["mounted"] != item["reference"]["nodes"] for r in rows):
                raise ValueError("unexpected mounted node count")
            if validate.snapshots(stage, item["input"]) != item["rgb_sha256"]:
                raise ValueError(f"{mode} does not match the archived scene")
            traces[mode] = rows
        for r in traces["full"]:
            if r["syncs"] and r["fallback"] != f"forced={r['syncs']}":
                raise ValueError("full replay was not forced")
        for r in traces["local"]:
            if r["phase"] == "up" and (not r["partial"] or r["fallback"] != "-"):
                raise ValueError("update missed the local path")
            if r["action"] == "one" and r["phase"] == "up" and r["planned"] > 20:
                raise ValueError("single update planned unrelated branches")
        hashes = compare_surfaces(Path(tmp) / "full", Path(tmp) / "local",
                                  traces["local"], item["input"])
        run.write(folder / "pixels.json", hashes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("input", "out", "before", "after"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--samples", type=int, default=10)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    if args.samples < 2 or args.samples % 2:
        parser.error("samples must be positive and even")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = args.input.resolve(strict=True)
    cases = read(root / "results.json")
    before, after = args.before.resolve(strict=True), args.after.resolve(strict=True)
    tools = {"before": before, "local": after, "full": after}
    digest = {name: run.sha(path) for name, path in tools.items()}
    if digest["before"] not in read(root / "config.json")["tools"].values():
        raise ValueError("baseline executable differs from the archived run")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("RUVUE_", "WALL_"))}
    seed = root / "seed/view.rvui"
    for host in (before, after):
        subprocess.run([host], env=dict(env, WALL_VERIFY=str(seed)), cwd=out,
                       check=True, timeout=30)
    run.write(out / "config.json", dict(tools=digest, samples=args.samples))
    for name, item in cases.items():
        print("Verifying", name, flush=True)
        view = root / name / "view.rvui"
        if (run.sha(view) != item["reference"]["view_sha256"]
                or run.sha(root / name / "src/App.rv") != item["input"]["sha256"]):
            raise ValueError(f"input drift in {name}")
        folder = out / name
        folder.mkdir()
        verify(tools, view, item, env, folder)
    if args.verify_only:
        return
    start = time.perf_counter()
    results = {name: {mode: run.groups() for mode in ("before", "local")} for name in cases}
    for i in (1, 2):
        for name in (list(cases) if i == 1 else reversed(cases)):
            print("Pass", i, name, flush=True)
            for mode in (("before", "local") if i == 1 else ("local", "before")):
                folder = out / name / mode
                meta = cases[name]
                records = replay(tools[mode], root / name / "view.rvui", meta["input"],
                                 env, folder, str(i), args.samples + 2)
                validate.compare(records, meta["states"])
                group = results[name][mode]
                group["mounts"].append(records[0])
                for r in records:
                    if r["phase"] == "up" and r["index"] > 2:
                        group[r["action"]].append(r)
    for name, modes in results.items():
        for mode, group in modes.items():
            for action in run.groups():
                summary = run.summarize(group[action])
                keys = {"n", "mounted", "total_us", "arrival_us", "after_arrival_us",
                        "dispatch_us", "frames", "changes", "apply_us", "install_us"}
                group[action] = {k: v for k, v in summary.items() if k in keys}
            print(name, mode, *(round(group[k]["total_us"]["median"] / 1000, 3)
                                for k in run.groups()))
    run.write(out / "results.json", results)
    print(f"Replay time {time.perf_counter() - start:.1f}s")


if __name__ == "__main__":
    main()
