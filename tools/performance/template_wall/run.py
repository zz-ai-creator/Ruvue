"""Reproducible native Ruvue/Ruvis template and stylesheet benchmark."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import runpy
import statistics
import subprocess
import time

import fixture
import stage
import validate


def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf8")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(out, ruvis, tools, env):
    seed = out / "seed"
    fixture.generate(seed, 1)
    stage.compiler(out / "compiler")
    stage.host(out / "host", seed, ruvis)
    for name in ("compiler", "host"):
        subprocess.run(["cargo", "build", "--release", "-j1", "--manifest-path",
                        out / name / "Cargo.toml"], check=True, env=env, cwd=stage.REPO)
    for binary in tools:
        if not binary.is_file():
            raise FileNotFoundError(binary)


def invoke(args, env, log):
    with log.open("w", encoding="utf8") as output:
        proc = subprocess.run(args, stdout=output, cwd=log.parent, env=env, timeout=600)
    proc.check_returncode()
    return log.read_text(encoding="utf8")


def compile_view(binary, folder, env, run):
    output = invoke([binary, folder], env, folder / f"{run}.compile.txt")
    keys = "nodes bytes lower_us encode_us host_us".split()
    result = dict(zip(keys, map(int, output.split()), strict=True))
    result["compile_us"] = sum(result[k] for k in keys[2:])
    result["view_sha256"] = sha(folder / "view.rvui")
    result["host_sha256"] = sha(folder / "host.rs")
    return result


def render(binary, folder, meta, env, run, repeats, *, tracing, capture=False):
    options = dict(env, WALL_VIEW=str(folder / "view.rvui"), WALL_REPEATS=str(repeats),
                   WALL_WIDTH=str(meta["width"]), WALL_HEIGHT=str(meta["height"]),
                   WALL_CELLS=str(meta["cells"]))
    if tracing:
        options["RUVUE_FRAME_TRACE"] = "1"
    if capture:
        options["WALL_SNAPSHOTS"] = str(folder)
    output = invoke([binary], options, folder / f"{run}.host.txt")
    records = validate.parse(output, repeats)
    if any(bool(r["syncs"]) != tracing for r in records if r["phase"] == "up"):
        raise ValueError("unexpected profiling mode")
    if any(r["mounted"] != meta["compiled_nodes"] for r in records):
        raise ValueError("not all compiled nodes were mounted")
    write(folder / f"{run}.json", records)
    return records


def summarize(records):
    result = {"n": len(records)}
    for k, v in records[0].items():
        if not isinstance(v, int) or k == "index":
            continue
        values = sorted(r[k] for r in records)
        result[k] = {"median": statistics.median(values),
                     "p95": values[math.ceil(.95 * len(values)) - 1], "max": values[-1]}
    if "fallback" in records[0] and records[0]["syncs"]:
        result["fallback"] = {v: sum(r["fallback"] == v for r in records)
                              for v in sorted({r["fallback"] for r in records})}
    return result


def groups():
    return {"mounts": [], **{name: [] for name in validate.ACTIONS[1:]}}


def measure(out, cases, tools, env, runs, samples):
    compiler, host = tools
    seed = out / "seed"
    fixture.generate(seed, 1)
    seed_host = compile_view(compiler, seed, env, "check")["host_sha256"]
    subprocess.run([host], check=True, env=dict(env, WALL_VERIFY=str(seed / "view.rvui")),
                   timeout=30, cwd=seed)
    collected = {}
    for name, meta in cases.items():
        folder = out / name
        print("Checking", name, flush=True)
        ref = compile_view(compiler, folder, env, "check")
        if ref["host_sha256"] != seed_host:
            raise ValueError(f"{name} requires a different native host")
        meta["compiled_nodes"] = ref["nodes"]
        proof = render(host, folder, meta, env, "check", 2, tracing=True, capture=True)
        states = {r["action"]: r["digest"] for r in proof if r["index"] <= 1
                  and r["phase"] != "down"}
        validate.compare(proof, states)
        pixels = validate.snapshots(folder, meta)
        if meta["mode"] != "wall" and pixels != collected[f"wall-{meta['rows']}"]["rgb_sha256"]:
            raise ValueError("full surface mismatch between equivalent stylesheets")
        collected[name] = dict(input=meta, rgb_sha256=pixels, states=states, reference=ref,
                               compiles=[], trace=groups(), **groups())
    for run in range(1, runs + 1):
        order = list(cases) if run % 2 else list(reversed(cases))
        for name in order:
            item, folder = collected[name], out / name
            print(f"Pass {run}/{runs} {name}", flush=True)
            timing = compile_view(compiler, folder, env, run)
            for k in ("view_sha256", "host_sha256"):
                if timing[k] != item["reference"][k]:
                    raise ValueError(f"unstable {name} {k}")
            item["compiles"].append(timing)
            write(folder / f"{run}.compile.json", timing)
            for tracing in ((False, True) if run % 2 else (True, False)):
                label = f"{run}-trace" if tracing else str(run)
                frames = render(host, folder, cases[name], env, label, samples + 2, tracing=tracing)
                validate.compare(frames, item["states"])
                group = item["trace"] if tracing else item
                group["mounts"].append(frames[0])
                for r in frames:
                    if r["phase"] == "up" and r["index"] > 2:
                        group[r["action"]].append(r)
    for item in collected.values():
        item["compiles"] = summarize(item["compiles"])
        for group in (item, item["trace"]):
            for key in groups():
                summary = summarize(group[key])
                if group is item:
                    keep = ("n", "total_us", "arrival_us", "after_arrival_us", "apply_us",
                            "dispatch_us", "install_us", "mounted", "frames", "changes", "passes")
                    summary = {k: v for k, v in summary.items() if k in keep}
                group[key] = summary
    return collected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path, help="new output directory")
    parser.add_argument("--rows", type=int, nargs="+", default=[2, 10, 40])
    parser.add_argument("--runs", type=int, default=2)
    parser.add_argument("--samples", type=int, default=10, help="even count per process after warmup")
    parser.add_argument("--generate-only", action="store_true")
    parser.add_argument("--bin-dir", type=Path,
                        help="use an already built pair of release binaries from this checkout")
    snapshot = runpy.run_path(str(stage.REPO / "tools/ruvis_snapshot.py"))
    default = snapshot["LOCAL"] if snapshot["LOCAL"].is_dir() else None
    parser.add_argument("--ruvis", type=Path, default=os.environ.get("RUVIS_PATH") or default,
                        help="verified Ruvis snapshot, pinned checkout or its crates/ruvis")
    args = parser.parse_args()
    if min(args.rows) < 1 or max(args.rows) > 128 or len(set(args.rows)) != len(args.rows):
        parser.error("expected distinct row counts in 1..128")
    if args.runs < 1 or args.samples < 2 or args.samples % 2:
        parser.error("runs must be positive and samples must be positive and even")
    if not args.generate_only and not args.ruvis:
        parser.error("specify --ruvis or RUVIS_PATH")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    cases = {f"wall-{n}": fixture.generate(out / f"wall-{n}", n) for n in args.rows}
    largest = max(args.rows)
    for mode in ("short", "shared"):
        name = f"{mode}-{largest}"
        cases[name] = fixture.generate(out / name, largest, mode=mode)
    if (cases[f"wall-{largest}"]["template_sha256"] != cases[f"short-{largest}"]["template_sha256"]
            or cases[f"short-{largest}"]["css_sha256"] != cases[f"shared-{largest}"]["css_sha256"]):
        raise ValueError("experimental controls differ")
    if args.generate_only:
        print(json.dumps(cases, indent=2))
        return
    ruvis = args.ruvis.resolve(strict=True)
    if (ruvis / "crates/ruvis/Cargo.toml").is_file():
        ruvis = ruvis / "crates/ruvis"
    checkout = ruvis.parents[1]
    if (checkout / "crates/ruvis-skia").is_dir():
        revision = snapshot["verify_snapshot"](checkout)
    else:
        revision = subprocess.check_output(["git", "-C", ruvis, "rev-parse", "HEAD"], text=True).strip()
    target = Path(os.environ.get("CARGO_TARGET_DIR", out / "target")).resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith(("WALL_", "RUVUE_"))}
    env.update(RUVIS_PATH=str(ruvis), CARGO_TARGET_DIR=str(target))
    ext = ".exe" if os.name == "nt" else ""
    binaries = args.bin_dir.resolve() if args.bin_dir else target / "release"
    tools = [binaries / ("rv-wall-" + name + ext) for name in ("compile", "host")]
    if not args.bin_dir:
        build(out, ruvis, tools, env)
    config = dict(platform=platform.platform(), samples=args.samples, runs=args.runs,
                  tools={p.name: sha(p) for p in tools}, prebuilt=bool(args.bin_dir),
                  ruvis=revision,
                  rustc=subprocess.check_output(["rustc", "-V"], text=True).strip())
    write(out / "config.json", config)
    start = time.perf_counter()
    results = measure(out, cases, tools, env, args.runs, args.samples)
    write(out / "results.json", results)
    print("case         compile    mount      one    batch     tone   (median ms)")
    for name, summary in results.items():
        values = [summary["compiles"]["compile_us"]["median"]]
        values += [summary[k]["total_us"]["median"] for k in ("mounts", "one", "batch", "tone")]
        print(f"{name:11}", *(f"{v / 1000:8.2f}" for v in values))
    print(f"Validated in {time.perf_counter() - start:.1f}s. Results in {out}")


if __name__ == "__main__":
    main()
