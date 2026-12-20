"""Interleave two Windows release builds. Run against an isolated copy of the app."""
import argparse
import json
import math
import shutil
import os
from pathlib import Path
import runpy
import statistics
import subprocess
import tempfile

launch = runpy.run_path(str(Path(__file__).with_name("bench-startup.py")))["run"]


def profile(exe, steps, rounds):
    opts = json.dumps(dict(command="measure", theme="light", scale=1))
    # First line enters the view. Only reversible actions are repeated.
    prefix = steps[:-2]
    pair = steps[-2:]
    actions = prefix + [item for _ in range(rounds + 1) for i in range(2)
                        for item in (pair[i], {"assertVisible": pair[1-i]["click"]})]
    result = subprocess.run([exe, opts], cwd=exe.parent,
                            env=dict(os.environ, RUVUE_TRACE="1"),
                            input=json.dumps(actions) + "\n", text=True, encoding="utf8",
                            capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError((exe, result.stderr[-800:]))
    start, rows, done = map(json.loads, result.stdout.splitlines())
    assert not start["debug"] and len(rows) == len(actions), (start, done)
    measured = rows[-4 * rounds:]
    samples = [row["trace"] for row in measured[::2]]
    assert all(row["styled"] for row in samples), "No style update recorded"
    return [dict({k: row[k] for k in ("styleMs", "syncMs", "layoutMs", "styled", "paintMs")},
                 idleStyleMs=idle["trace"]["styleMs"], idleStyled=idle["trace"]["styled"])
            for row, idle in zip(samples, measured[1::2], strict=True)]


def parity(folder, app, scenario):
    with tempfile.TemporaryDirectory() as tmp:
        reference = None
        for mode in ("static", "dynamic"):
            for label in ("base", "candidate"):
                key = f"{label}-{app}-{mode}"
                exe = (folder / f"run-{key}" / "app.exe").resolve()
                png = Path(tmp) / (key + ".png")
                for command in ("test", "render"):
                    opts = dict(theme="light", scale=1, command=command,
                                scenario=str(scenario.resolve()), output=str(png))
                    result = subprocess.run([exe, json.dumps(opts)], cwd=exe.parent,
                                            capture_output=True, timeout=90)
                    if result.returncode:
                        raise RuntimeError((key, command, result.stderr[-800:]))
                    if command == "test":
                        print(key, len(json.loads(result.stdout)["steps"]), "steps")
                pixels = png.read_bytes()
                if reference is None:
                    reference = pixels
                if pixels != reference:
                    raise ValueError(f"{key} differs from the static baseline")


def bench(folder, key, rounds, mode):
    paths = {k: (folder / (k + "-" + key) / "app.exe").resolve() for k in ("base", "candidate")}
    results = {k: [] for k in paths}
    title = {"fluent": "Fluent buttons", "daisy": "Pulse · Artist dashboard", "m615": "RV Explorer"}[key.split("-")[0]]
    if mode == "compatibility":
        assert key.endswith("-dynamic")
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp)
            for host, wire in (("candidate", "base"), ("base", "candidate")):
                shutil.copy2(paths[host], dest / "app.exe")
                shutil.copy2(paths[wire].with_suffix(".rvui"), dest / "app.rvui")
                sample = launch(dest / "app.exe", dest / f"{host}.txt", title)
                print(key, host, wire, sample["launch_to_present"], flush=True)
        return
    if mode == "startup":
        with tempfile.TemporaryDirectory() as tmp:
            for i in range(rounds+1):
                for name in list(paths)[::1 if i % 2 else -1]:
                    sample = launch(paths[name], Path(tmp) / f"{i}-{name}.txt", title)
                    if i:
                        results[name].append(sample)
    else:
        actions = json.loads((folder.parent / (key.split("-")[0]+"-steps.json")).read_bytes())
        for i in range(3):
            for name in list(paths)[::1 if i % 2 else -1]:
                exe = folder / ("run-" + name + "-" + key) / "app.exe"
                results[name].extend(profile(exe.resolve(), actions, rounds))
    for name, rows in results.items():
        exe = paths[name]
        data = {"samples": rows, "median": {k: statistics.median(r[k] for r in rows) for k in rows[0]}}
        data["p90"] = {k: sorted(r[k] for r in rows)[math.ceil(.9 * len(rows)) - 1] for k in rows[0]}
        data["bytes"] = sum(f.stat().st_size for f in exe.parent.iterdir()
                            if f.suffix in (".exe", ".rvui", ".dll"))
        (folder / f"{mode}-{name}-{key}.json").write_text(json.dumps(data, indent=2))
        print(key, name, data["bytes"], {k: v for k,v in data["median"].items()
              if k in ("launch_to_present","visible","peak_working_set_bytes","styleMs","styled")}, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("mode", choices=("startup", "styles", "compatibility", "parity"))
    parser.add_argument("keys", nargs="+")
    parser.add_argument("--explorer-smoke", type=Path)
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    for key in args.keys:
        if args.mode == "parity":
            scenario = {"fluent": args.folder.parent / "fluent-steps.json",
                        "daisy": Path("examples/dashboard/test.json"),
                        "m615": args.explorer_smoke}.get(key)
            if not scenario:
                parser.error("Use fluent, daisy or m615 with --explorer-smoke")
            parity(args.folder, key, scenario)
        else:
            bench(args.folder, key, args.rounds, args.mode)
