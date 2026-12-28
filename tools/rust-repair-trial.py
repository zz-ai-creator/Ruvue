"""Record one operator's Rust component repair attempts, with untouched CLI evidence."""
import argparse
from hashlib import sha256
import json
import os
import uuid
from pathlib import Path
import subprocess
from time import perf_counter_ns, time_ns

START = """<template>
  <window width="280px" height="160px">
    <div>
      <text>Total {{ state }}</text>
      <button @click="add()">Add</button>
      <button @click="reset()">Reset</button>
    </div>
  </window>
</template>
<script lang="rust">
type State = i32;
fn add(value: &mut State) { *value += "2"; }
fn reset(value: &mut State) { *value = 1; }
</script>
"""
STEPS = [{"assertVisible": "Total 0"}]
for name, value in [("Add", 2), ("Add", 4), ("Reset", 0), ("Add", 2), ("Reset", 0)]:
    STEPS.extend([{"click": name}, {"assertVisible": f"Total {value}"}])


def digest(data):
    return sha256(data).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")


def renderer_identity(path):
    def git(*args):
        return subprocess.check_output(["git", "-C", path, *args], text=True).strip()

    if git("status", "--porcelain", "--untracked-files=normal"):
        raise ValueError("Use a clean Ruvis checkout")
    return git("rev-parse", "HEAD")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--start", choices=["human", "ai", "pilot"])
    args = parser.parse_args()
    cli, folder = args.cli.resolve(), args.folder.resolve()
    report = folder / "trial.json"
    source = folder / "App.rv"
    fingerprint = dict(protocol=4, cache="empty-per-trial", cli=digest(cli.read_bytes()), task=digest(START.encode()),
                       scenario=digest(json.dumps(STEPS).encode()),
                       rustc=subprocess.check_output(["rustc", "-Vv"], text=True))
    renderer = os.environ.get("RUVIS_PATH")
    if renderer:
        renderer = Path(renderer).resolve(strict=True)
        fingerprint["rendererCommit"] = renderer_identity(renderer)
    elif args.start in ("human", "ai"):
        parser.error("Set RUVIS_PATH to a clean Ruvis checkout for participant trials")
    cache = folder / ".trial-cache"
    marker = cache / "trial-id"
    if args.start:
        folder.mkdir(parents=True)
        cache.mkdir()
        marker.write_text(uuid.uuid4().hex, encoding="ascii")
        source.write_bytes(START.encode())
        trial = dict(cacheId=marker.read_text(encoding="ascii"), operator=args.start, environment=fingerprint, attempts=[], start=time_ns(),
                     startTick=perf_counter_ns())
    else:
        trial = json.loads(report.read_text(encoding="utf-8"))
        if trial["environment"] != fingerprint or trial.get("passed"):
            parser.error("Completed trial or changed CLI, task or compiler")
    if (cache.resolve() != cache or not marker.is_file()
            or marker.read_text(encoding="ascii") != trial["cacheId"]):
        parser.error("Missing or replaced trial cache")
    child_env = dict(os.environ, RUVUE_CACHE_DIR=str(cache), CARGO_TARGET_DIR=str(cache / "target"))
    if renderer:
        child_env["RUVIS_PATH"] = str(renderer)
    print("Edit only App.rv Rust functions. Start at zero, Add increases by two, Reset returns to zero.")
    step_file = folder / "steps.json"
    save(step_file, STEPS)
    attempt = folder / str(len(trial["attempts"]))
    snapshot = source.read_bytes()
    prefix = START.split("fn add(")[0].encode()
    if not snapshot.replace(b"\r\n", b"\n").startswith(prefix):
        parser.error("Only the Rust function bodies may change")
    attempt.mkdir()
    (attempt / "App.rv").write_bytes(snapshot)
    record = dict(submitted=time_ns(), submittedTick=perf_counter_ns(), source=digest(snapshot))
    trial["attempts"].append(record)
    for command in ("check", "test"):
        cmd = [cli, command, "App.rv", "--engine", "native", "--json"]
        if command == "test":
            cmd += ["--scenario", "steps.json"]
        start = perf_counter_ns()
        p = subprocess.run(cmd, capture_output=True, cwd=folder, env=child_env, timeout=600)
        end = perf_counter_ns()
        duration = (end - start) / 1e6
        (attempt / (command + ".json")).write_bytes(p.stdout)
        (attempt / (command + ".log")).write_bytes(p.stderr)
        result = json.loads(p.stdout)
        ok = p.returncode == 0 and result.get("ok") is True
        if command == "test":
            steps = result.get("steps", [])
            ok = ok and len(steps) == len(STEPS) and all(s["ok"] for s in steps)
        record[command] = dict(ms=duration, passed=ok, diagnostics=result.get("diagnostics"),
                               startTick=start, endTick=end, exitCode=p.returncode,
                               stdout=digest(p.stdout), stderr=digest(p.stderr))
        if not ok:
            for item in result.get("diagnostics", []):
                print(item.get("code"), item.get("file", ""), item.get("line", ""),
                      item.get("column", ""), item.get("message"))
            break
    if source.read_bytes() != snapshot:
        raise SystemExit("Source changed during measurement. Discard this trial.")
    end_tick = perf_counter_ns()
    if renderer and renderer_identity(renderer) != fingerprint["rendererCommit"]:
        raise SystemExit("Renderer changed during measurement. Discard this trial.")
    trial.update(passed=ok, repairs=len(trial["attempts"]) - 1, endTick=end_tick,
                 elapsedMs=(end_tick - trial["startTick"]) / 1e6)
    save(report, trial)
    print("passed", ok, "repairs", trial["repairs"], "elapsedMs", trial["elapsedMs"])
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
