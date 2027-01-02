"""Exercise current copy counters. Compare timings only for matching workloads."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys

from pixels import HERE, OUT, ROOT, require

HISTORY = ROOT / "target" / "web-trend" / "history.json"


def executable(name, *args):
    raw = subprocess.check_output(["cargo", *args, "--locked", "--message-format=json-render-diagnostics"])
    records = map(json.loads, raw.splitlines())
    path, = [r["executable"] for r in records if r.get("executable") and r["target"]["name"] == name]
    return path


def run(script, *args):
    subprocess.run([sys.executable, "-B", HERE / script, *args], check=True, timeout=1800)


def measure(cli, extended):
    surface = executable("bitmap_transfer", "build", "-p", "ruvue", "--example", "bitmap_transfer")
    run("pixels.py", cli, surface)
    if extended:
        backend = executable("ruvue_backend_ruvis", "test", "--no-run", "--lib", "-p", "ruvue-backend-ruvis")
        run("../watch-increment.py", backend, OUT / "watch.json")
        scene = executable("ruvis", "test", "--no-run", "--lib", "--manifest-path",
                           "vendor/ruvis/Cargo.toml", "-p", "ruvis", "--features", "ui,animation",
                           "--target-dir", os.environ.get("RU_ACCEPT_TARGET", ROOT / "target"))
        run("canvas-scene.py", scene, OUT / "scene.json")


def metrics(pixels, watch=None, scene=None):
    values = {}

    def add(key, rows, count):
        require(len(rows) == count and all(r["peakBytes"] > 0 and r["ms"] >= 0 for r in rows), key)
        values[key] = dict(ms=median(r["ms"] for r in rows), peakBytes=median(r["peakBytes"] for r in rows))

    add("surface", pixels["surface"], 5)
    require(all(r["addressChanges"] == 0 for r in pixels["surface"]), "Surface allocation moved")
    for column, mode in enumerate(("pixels", "single", "batch")):
        rows = []
        for item in pixels["canvas"]:
            samples = item["samples"]
            require(len(samples) == 9 and all(len(row) == 3 and all(v >= 0 for v in row) for row in samples), mode)
            rows.append(dict(ms=median(r[column] for r in samples[2:8]), peakBytes=item["peakBytes"]))
        add(mode, rows, 3)
    if watch is not None:
        for label in ("repeated", "alternating"):
            for n in (1000, 10000):
                key = f"{label}-{n}"
                rows = watch[key]["runs"]
                require(all(r["node_encodings"] == 0 and r["patch_bytes"] > 0 for r in rows), key)
                add(key, [dict(ms=r["total_us"]/1000, peakBytes=r["peak_bytes"]) for r in rows], 3)
        for width in (1920, 2560, 3840):
            for mode in ("local", "corners", "scaled", "clear", "full"):
                key = f"{width}-{mode}"
                row = scene[key]
                limit = {"corners":2048, "full":width*(width*9//16)*4}.get(mode,1024)
                require(len(row["samples"]) == 11 and all(s[4:] == [0,0,limit] for s in row["samples"]), key)
                add(key, [dict(ms=row["frame_ns"]/1e6, peakBytes=row["peak_bytes"])], 1)
    return values


def trend(history, point):
    previous = next((p for p in reversed(history) if p["profile"] == point["profile"]), None)
    lines = ["| Workload | ms | Change | Peak MiB | Change |","|---|---:|---:|---:|---:|"]
    for name, row in point["metrics"].items():
        prior = previous["metrics"].get(name, {}) if previous else {}
        def delta(field):
            return f"{row[field]/prior[field]-1:+.1%}" if prior.get(field) else "—"
        lines.append(f"| {name} | {row['ms']:.4f} | {delta('ms')} | {row['peakBytes']/1048576:.2f} | {delta('peakBytes')} |")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--extended", action="store_true")
    args = parser.parse_args()
    os.chdir(ROOT)
    OUT.mkdir(parents=True,exist_ok=True)
    measure(args.cli.resolve(), args.extended)
    def read(name):
        return json.loads((OUT / (name+".json")).read_bytes())
    pixels = read("pixels")
    values = metrics(pixels, read("watch") if args.extended else None,
                     read("scene") if args.extended else None)
    workloads = [HERE / name for name in ("Canvas.rv","canvas.json","pixels.py","performance.py",
                 "../../crates/ruvue/examples/bitmap_transfer.rs")]
    if args.extended:
        workloads.extend([HERE/"canvas-scene.py", HERE/"../watch-increment.py"])
    profile = [platform.system(),platform.machine(),platform.processor(),os.getenv("ImageOS","local"),
               subprocess.check_output(["rustc","-V"],text=True).strip(),args.extended,
               hashlib.sha256(b"".join(p.read_bytes() for p in workloads)).hexdigest()]
    point = dict(profile=profile, metrics=values, revision=pixels["revision"], renderer=pixels["renderer"],
                 run=os.getenv("GITHUB_RUN_ID","local"))
    history = json.loads(HISTORY.read_bytes()) if HISTORY.exists() else []
    table = trend(history, point)
    print(table)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"],"a",encoding="utf8") as out:
            print("### Web copy gates passed · timing and memory are informational\n\n"+table+"\n",file=out)
    HISTORY.parent.mkdir(parents=True, exist_ok=True)
    HISTORY.write_text(json.dumps(history[-29:]+[point],indent=2),encoding="utf8")
    (OUT/"trend.md").write_text(table+"\n",encoding="utf8")


if __name__ == "__main__":
    main()
