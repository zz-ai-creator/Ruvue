"""Interleave archived check-counter-paths runs and separate readiness from input."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess


def inputs(folder, row):
    path = folder / ("app.exe" if os.name == "nt" else "app")
    assert sha256(path.read_bytes()).hexdigest() == row["binary"]
    scenario = (folder / "steps.json").read_bytes()
    assert sha256(scenario).hexdigest() == row["scenario"]
    env = dict(os.environ, RUVUE_TRACE="1")
    for var in ("RUVUE_VIEW_WATCH", "RUVUE_VIEW_STDIN"):
        env.pop(var, None)
    wire = b""
    if row["view"]:
        view = json.loads((folder / "emit.json").read_bytes())["view"]
        view["mode"] = "inspect"
        wire = json.dumps(view).encode()
        assert sha256(wire).hexdigest() == row["view"]
        wire += b"\n"
        env["RUVUE_VIEW_WATCH"] = "1"
    cmd = [path, json.dumps(dict(command="measure", theme="light", scale=1))]
    return cmd, env, wire + scenario + b"\n", json.loads(scenario)


def execute(job, out, verify=False):
    cmd, env, data, scenario = job
    if verify:
        cmd = [cmd[0], json.dumps(dict(json.loads(cmd[1]), verifyFrames=True))]
    p = subprocess.run(cmd, cwd=cmd[0].parent, env=env, input=data, capture_output=True, timeout=60)
    out.with_suffix(".log").write_bytes(p.stderr)
    out.with_suffix(".jsonl").write_bytes(p.stdout)
    if p.returncode:
        raise RuntimeError((cmd, p.stderr[-500:]))
    return p.stdout


def measure(raw, scenario, mixed):
    ready, steps, done = map(json.loads, raw.splitlines())
    assert ready["debug"] and done["done"] and len(steps) == len(scenario) == 14
    values = {"ready": ready["readyMs"]}
    samples = {"One": [], "Many": []}
    for action, step in zip(scenario, steps):
        if "click" in action:
            worker = step["trace"]["worker"]
            native = worker["native"]
            if mixed:
                assert native["vmCalls"] == native["vmPackets"] == 1
                assert native["hostCallbacks"] == 0
            samples[action["click"]].append((step["ms"], worker["executionMs"],
                                              native["vmElapsedNs"] / 1e6))
    for key, group in samples.items():
        assert len(group) == 3
        for index, metric in enumerate(["step", "worker", "vm"]):
            if mixed or metric != "vm":
                values[key + "_" + metric] = median(v[index] for v in group)
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "output"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--audit", type=Path, help="Read existing raw timing logs, validate frames separately")
    parser.add_argument("--summary", type=Path, help="Publish compact per-process timings and frame hashes")
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True)
    jobs = {}
    reports = {}
    for version, base in (("before", args.before.resolve()), ("after", args.after.resolve())):
        rows = json.loads((base / "results.json").read_bytes())
        for name, row in rows.items():
            root = out / version / name
            root.mkdir(parents=True)
            jobs[version, name] = inputs(base / name, row)
            reports[version, name] = dict(binary=row["binary"], view=row["view"], samples=[])
    names = sorted(name for version, name in jobs if version == "before")
    assert len(names) == 9 and len(jobs) == 18
    assert len({job[2].splitlines()[-1] for job in jobs.values()}) == 1
    for name in names:
        for file in ("App.rv", "Caption.rv"):
            assert (args.before / name / file).read_bytes() == (args.after / name / file).read_bytes()
    for i in range(30):
        shift = i % len(names)
        for name in names[shift:] + names[:shift]:
            for version in (("after", "before") if i % 2 else ("before", "after")):
                job = jobs[version, name]
                raw = ((args.audit / version / name / f"{i}.jsonl").read_bytes() if args.audit else
                       execute(job, out / version / name / str(i)))
                row = measure(raw, job[3], "-mixed-" in name)
                reports[version, name]["samples"].append(row)
    for (version, name), row in reports.items():
        samples = row["samples"]
        row["medianMs"] = {field: median(s[field] for s in samples) for field in samples[0]}
        print(version, name, *(round(v, 3) for v in row["medianMs"].values()))
    summary = {v: {name: reports[v, name] for name in names} for v in ("before", "after")}
    if args.audit:
        assert json.loads((args.audit / "results.json").read_bytes()) == summary
    reference = None
    for (version, name), job in jobs.items():
        raw = execute(job, out / version / name / "frames", verify=True)
        _, steps, done = map(json.loads, raw.splitlines())
        assert done["done"] and len(steps) == len(job[3])
        observed = [(s["frame"], s["events"], s["elements"]) for s in steps]
        if reference is None:
            reference = observed
        assert observed == reference, (version, name)
    (out / "results.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out / "frames.json").write_text(json.dumps([str(frame) for frame, _, _ in reference]))
    if args.summary:
        packed = {"frameHashes": [str(frame) for frame, _, _ in reference]}
        for version, groups in summary.items():
            packed[version] = {}
            for name, group in groups.items():
                samples = group["samples"]
                columns = {k: [s[k] for s in samples] for k in samples[0]}
                packed[version][name] = {k: v for k, v in group.items() if k != "samples"}
                packed[version][name]["seriesMs"] = columns
        args.summary.write_text(json.dumps(packed, indent=2) + "\n")
    print("Identical frame hashes, elements and events across", len(jobs), "hosts")


if __name__ == "__main__":
    main()
