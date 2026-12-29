"""Cross the two Ruvue planners with two independent CPU renderer builds."""
import argparse
import hashlib
import math
import os
from pathlib import Path
import subprocess
import tempfile

import compare
import fixture
import run
import validate

MODES = ("before", "frontend", "backend", "joint")
FULL = dict(RUVUE_FORCE_FULL_SYNC="1", WALL_NO_LAYOUT_OPT="1", WALL_FULL_PAINT="1")
FIELDS = ("action index phase frame dispatch_us ready_us total_us before changes busy queued "
          "pending passes layout_us paint_us painted regions panels labels arrival_us").split()


def timeline(path):
    events = {}
    for line in path.read_text().splitlines():
        r = {k: (v if k in ("phase", "action") else int(v))
             for k, v in zip(FIELDS, line.split(), strict=True)}
        key = "{action}-{index}-{phase}".format(**r)
        frames = events.setdefault(key, [])
        if r["frame"] != len(frames) + 1:
            raise ValueError(f"unexpected frame order at {key}")
        frames.append(r)
    return events


def frame_proof(records, meta, final, intermediate):
    """Identify button feedback separately from the state of the matrix."""
    cut = meta["width"] * fixture.HEAD * 4
    steps = timeline(intermediate / "frames.txt")
    previous = None
    for row in records:
        key = "{action}-{index}-{phase}".format(**row)
        result = (final / f"{key}.pixels").read_bytes()
        frames = steps[key]
        if len(frames) != row["frames"]:
            raise ValueError(f"missing frame in {key}")
        for i, event in enumerate(frames, 1):
            px = (intermediate / f"{key}-{i}.pixels").read_bytes()
            if len(px) != len(result) or (i == len(frames) and px != result):
                raise ValueError(f"invalid frame readback at {key}")
            event["sha256"] = hashlib.sha256(px).hexdigest()
            if previous is None:
                continue
            for name, area in (("toolbar", slice(None, cut)), ("matrix", slice(cut, None))):
                same = px[area] == previous[area]
                done = px[area] == result[area]
                event[name] = ("unchanged" if same and done else "previous" if same else
                               "final" if done else "other")
            if row["phase"] == "up" and event["matrix"] == "other":
                raise ValueError(f"torn intermediate matrix at {key}")
        previous = result
    return steps


def verify_case(tools, folder, view, item, env):
    """The full Skia oracle bypasses both sparse layout and retained drawing."""
    meta = item["input"]
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        base = Path(tmp)
        surfaces = {}
        reference = None
        runs = dict(oracle=("joint", FULL), backend=("backend", {}), joint=("joint", {}))
        if "previous" in tools:
            runs["previous"] = ("previous", {})
        for mode, (binary, flags) in runs.items():
            stage, audit = folder / mode, base / mode
            stage.mkdir()
            audit.mkdir()
            opts = dict(env, **flags)
            if mode in ("joint", "previous"):
                frames = base / (mode + "-frames")
                frames.mkdir()
                opts["WALL_FRAMES"] = str(frames)
            rows = compare.replay(tools[binary], view, meta, opts, stage, "verify", 2,
                                  trace=True, audit=audit)
            hashes = validate.snapshots(stage, meta)
            if any(r["mounted"] != item["reference"]["nodes"] for r in rows):
                raise ValueError(f"node count differs in {mode}")
            if mode == "oracle":
                reference = {r["action"]: r["digest"] for r in rows
                             if r["phase"] == "mount" or (r["index"] == 1 and r["phase"] == "up")}
                run.write(folder / "states.json", reference)
                run.write(folder / "rgb.json", hashes)
                for r in rows:
                    if r["syncs"] and r["fallback"] != f"forced={r['syncs']}":
                        raise ValueError("no full planner")
            else:
                surfaces[mode] = compare.compare_surfaces(base / "oracle", audit, rows, meta)
            validate.compare(rows, reference)
            if mode == "backend":
                # A reused build-script artifact can silently pair the new planner twice.
                for r in rows:
                    if r["phase"] == "up" and (r["partial"] or r["planned"] < r["mounted"]):
                        raise ValueError("the baseline renderer host did not run the original planner")
            if mode in ("joint", "previous"):
                for r in rows:
                    if r["phase"] == "up" and (r["fallback"] != "-" or not r["partial"]):
                        raise ValueError("unexpected full planner on fixed tree")
                    if r["phase"] == "up" and r["action"] == "one" and r["planned"] > 20:
                        raise ValueError("unrelated templates were updated")
                filename = "frames.json" if mode == "joint" else "previous-frames.json"
                run.write(folder / filename, frame_proof(rows, meta, audit, frames))
        run.write(folder / "pixels.json", surfaces)
    return reference


def describe(rows):
    """Nearest-rank percentiles. Preserve unrounded microseconds for threshold checks."""
    summary = run.summarize(rows)
    values = sorted(r["total_us"] for r in rows)
    summary["total_us"]["p99"] = values[math.ceil(.99 * len(values)) - 1]
    summary["over_16670_us"] = sum(t > 16670 for t in values)
    # Rendering time belongs to the same release. A zero paint sample here
    # can mean disabled timing, so do not silently treat it as front-end time.
    if any(not 0 <= r.get("paint_us", 0) <= r["total_us"] for r in rows):
        raise ValueError("invalid paint duration")
    if all(r.get("paint_us") for r in rows):
        other = sorted(r["total_us"] - r["paint_us"] for r in rows)
        summary["nonpaint_us"] = run.summarize([{"us": t} for t in other])["us"]
        summary["nonpaint_us"]["p99"] = other[math.ceil(.99 * len(other)) - 1]
        summary["over_3000_us"] = sum(t > 3000 for t in other)
    return summary


def collect(rows, grouped):
    grouped["mounts"].append(rows[0])
    for r in rows:
        if r["phase"] == "up" and r["index"] > 2:
            grouped[r["action"]].append(r)


def timed(tools, folder, view, meta, env, states, n, trace=False):
    modes = tuple(tools) if not trace else tuple(m for m in tools if m in ("before", "joint", "previous"))
    groups = {mode: run.groups() for mode in modes}
    for i, order in enumerate((modes, reversed(modes)), 1):
        for mode in order:
            print("trace" if trace else "time", folder.name, i, mode, flush=True)
            stage = folder / mode
            stage.mkdir(exist_ok=True)
            opts = dict(env)
            label = f"profile-{i}" if trace else f"pass-{i}"
            if mode in ("joint", "previous") and trace:
                out = stage / f"timeline-{i}"
                out.mkdir()
                opts["WALL_FRAMES"] = str(out)
            records = compare.replay(tools[mode], view, meta, opts, stage, label, n + 2, trace=trace)
            validate.compare(records, states[mode])
            collect(records, groups[mode])
    return {m: {a: describe(v) for a, v in g.items()} for m, g in groups.items()}


def sustained(tools, dest, view, meta, env, reference, samples):
    groups = {m: run.groups() for m in ("previous", "joint") if m in tools}
    for i in range(4):
        for mode in (list(groups) if i % 2 == 0 else reversed(groups)):
            print("sustained", i + 1, mode, flush=True)
            rows = compare.replay(tools[mode], view, meta, env, dest / mode,
                                  f"sustained-{i + 1}", samples // 4 + 2)
            validate.compare(rows, reference)
            collect(rows, groups[mode])
    return {m: {a: describe(v) for a, v in group.items()} for m, group in groups.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in (*MODES, "input", "out"):
        parser.add_argument("--" + arg, type=Path, required=True)
    parser.add_argument("--previous", type=Path, help="joint host before event coalescing")
    parser.add_argument("--samples", type=int, default=10)
    parser.add_argument("--sustained", type=int, default=120)
    parser.add_argument("--render-timing", action="store_true",
                        help="time painting during sustained Skia runs without frame tracing")
    parser.add_argument("--verify-only", action="store_true")
    parser.add_argument("--case", default="wall-40")
    args = parser.parse_args()
    if args.samples < 2 or args.samples % 2 or args.sustained < 8 or args.sustained % 8:
        parser.error("samples must be positive and even, sustained a positive multiple of 8")
    tools = {m: getattr(args, m).resolve(strict=True) for m in MODES}
    if args.previous:
        tools["previous"] = args.previous.resolve(strict=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith(("RUVUE_", "WALL_"))}
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    root = args.input.resolve(strict=True)
    cases = compare.read(root / "results.json")
    if args.case not in cases:
        raise ValueError("the requested case is absent from the baseline")
    fingerprints = {m: run.sha(v) for m, v in tools.items()}
    if fingerprints["before"] not in compare.read(root / "config.json")["tools"].values():
        raise ValueError("baseline host changed")
    run.write(out / "config.json", dict(tools=fingerprints, samples=args.samples,
                                        sustained=args.sustained, case=args.case, render_timing=args.render_timing))
    for exe in tools.values():
        subprocess.run([exe], check=True, timeout=30, cwd=out,
                       env=dict(env, WALL_VERIFY=str(root / "seed/view.rvui")))
    references = {}
    rgb_by_size = {}
    for name, item in cases.items():
        print("verify", name, flush=True)
        view, folder = root / name / "view.rvui", out / name
        if (run.sha(view) != item["reference"]["view_sha256"]
                or run.sha(view.parent / "src/App.rv") != item["input"]["sha256"]):
            raise ValueError(f"input changed in {name}")
        folder.mkdir()
        skia = verify_case(tools, folder, view, item, env)
        rgb = compare.read(folder / "rgb.json")
        if rgb != rgb_by_size.setdefault(item["input"]["cells"], rgb):
            raise ValueError("equivalent CSS variants have different pixels")
        references[name] = {"before": item["states"], "frontend": item["states"],
                            "backend": skia, "joint": skia, "previous": skia}
    if args.verify_only:
        return
    name = args.case
    folder, view = out / name, root / name / "view.rvui"
    meta = cases[name]["input"]
    refs = references[name]
    run.write(out / "results.json", timed(tools, folder, view, meta, env, refs, args.samples))
    measured = dict(env, WALL_RENDER_TIMING="1") if args.render_timing else env
    stats = sustained(tools, folder, view, meta, measured, refs["joint"], args.sustained)
    if args.render_timing and any("nonpaint_us" not in s for group in stats.values()
                                   for key, s in group.items() if key != "mounts"):
        raise ValueError("missing render timing, rebuild both hosts with the current probe")
    run.write(out / "sustained.json", stats)
    run.write(out / "profile.json", timed(tools, folder, view, meta, env, refs, 6, trace=True))


if __name__ == "__main__":
    main()
