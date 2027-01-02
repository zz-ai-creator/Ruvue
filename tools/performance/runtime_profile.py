"""RO native workload. Run from the pinned worktree with the development SDK configured."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys

import psutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BASE = "6c58f0468f86d66ab3cc6c7ba8c63d34bbaba9c8"
CASES = ("Text", "Color", "Single", "Dense", "Reverse", "Resize")
SIZES = (100, 1000, 10000)


def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf8")


def sample(exe, size, run, phase, log, verify=False):
    env = dict(os.environ, RO_ROWS=str(size))
    for key in ("RUVUE_TRACE", "RUVUE_NATIVE_FULL", "RUVUE_FORCE_FULL_SYNC", "RUVUE_NATIVE_PRUNE",
                "RUVUE_NATIVE_PAINT_ONLY", "RUVUE_NATIVE_SCROLL_NAVIGATION"):
        env.pop(key, None)
    if phase != "plain":
        env["RUVUE_TRACE"] = "1"
    with log.open("wb") as err, subprocess.Popen(
        [exe, json.dumps(dict(command="measure", verifyFrames=verify))], env=env, stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=err, text=True, encoding="utf8"
    ) as child:
        try:
            info = json.loads(child.stdout.readline())
            require(info["debug"] is False, info)
            process = psutil.Process(child.pid)
            initial = process.memory_info()
            rows = []
            offset = run % len(CASES)
            for case in CASES[offset:] + CASES[:offset]:
                # Pairs restore ordering, size, theme and row contents.
                for warm, count in ((True, 2), (False, 4 if phase != "count" else 2)):
                    print(json.dumps([{"click": case}] * count), file=child.stdin, flush=True)
                    reply = json.loads(child.stdout.readline())
                    require(isinstance(reply, list) and len(reply) == count, str(reply)[:300])
                    mem = process.memory_info()
                    for i, row in enumerate(reply):
                        require(row["ms"] > 0 and row["pixels"] > 0, row)
                        if phase != "plain":
                            t = row["trace"]
                            require(t["sceneRowRoots"] == size + int(case == "Resize" and i % 2 == 0), t)
                            require(t["worker"]["events"] > 0 and t["worker"]["patchEntries"] > 0, t)
                            if phase == "count" and not verify:
                                require("counts" in t, t)
                        if not warm:
                            rows.append(dict(row, case=case, run=run, size=size, phase=phase,
                                             step=i, private=mem.private, rss=mem.rss, peak=mem.peak_wset,
                                             initial=initial.private, ready=info["readyMs"]))
            child.stdin.close()
            require(child.wait(timeout=15) == 0, log)
            return rows
        finally:
            if child.poll() is None:
                child.kill()


def measure(exe, out, phase, runs):
    with (out / f"{phase}.jsonl").open("x", encoding="utf8") as f:
        for run in range(runs):
            for size in SIZES:
                print(phase, size, run, flush=True)
                rows = sample(exe, size, run, phase, out / f"{phase}-{size}-{run}.log")
                for row in rows:
                    print(json.dumps(row), file=f)
                f.flush()


FIELDS = "getter bridge retained output array local".split()
VISITS = "workerSlots arraySlots evalSlots rowLoop keyLoop comparedRows inPlaceCopies inPlaceBytes".split()


def instrument(exe, out):
    from native_dispatch import replace_once, snapshot
    host = exe.parent
    work = out / "probe"
    work.mkdir()
    shutil.copyfile(host / "Cargo.lock", work / "Cargo.lock")
    manifest = (host / "Cargo.toml").read_text(encoding="utf8")
    (work / "Cargo.toml").write_text(replace_once(
        manifest, (ROOT / "crates/ruvue-runtime").as_posix(), "runtime"), encoding="utf8")
    snapshot(work / "runtime")
    src = work / "runtime/src"
    with (src / "lib.rs").open("a", encoding="utf8") as f:
        f.write("""
pub mod ro_probe {
    use std::sync::atomic::{AtomicU64,Ordering::Relaxed};
    static N:[AtomicU64;20]=[const{AtomicU64::new(0)};20];
    pub fn add(i:usize,n:usize){N[i].fetch_add(n as u64,Relaxed);}
    pub fn copy(i:usize,s:&str){add(i,1);add(i+1,s.len());}
    pub fn take()->[u64;20]{std::array::from_fn(|i|N[i].swap(0,Relaxed))}
}
""")
    main = (host / "main.rs").read_text(encoding="utf8")
    check = "for (index,(item,prev)) in items.iter().zip(previous).enumerate(){"
    main = replace_once(main, check, check + "ruvue_runtime::ro_probe::add(17,1);")
    require(main.count("item.title.clone()") == 3, "getter drift")
    main = main.replace("item.title.clone()", "{ruvue_runtime::ro_probe::copy(0,&item.title);item.title.clone()}")
    main = replace_once(main, "Value::String(s) => s.clone(),",
                        "Value::String(s) => {ruvue_runtime::ro_probe::copy(2,s);s.clone()},")
    reset = "fn reset_trace(&mut self) {"
    main = replace_once(main, reset, reset + "\nruvue_runtime::ro_probe::take();")
    marker = 'data["worker"] = json!({'
    main = replace_once(main, marker, 'data["counts"] = json!(ruvue_runtime::ro_probe::take());\n' + marker)
    (work / "main.rs").write_text(main, encoding="utf8")
    view, arrays = "native_view.rs", "worker/arrays.rs"

    def patch(name, old, new):
        path = src / name
        path.write_text(replace_once(path.read_text(encoding="utf8"), old, new), encoding="utf8")

    for marker, ref, index in [("self.last[i].clone()", "&self.last[i]", 4), ("output(v.clone())?", "v", 6)]:
        patch(view, marker, f"{{if let Scalar::String(s)={ref}{{crate::ro_probe::copy({index},s);}} {marker}}}")
    patch("native_view/lists.rs", "output(v.clone())?",
          "{if let Scalar::String(s)=&v{crate::ro_probe::copy(6,s);} output(v.clone())?}")
    patch("native_view/lists.rs", "=> old.clone_from(new),\n                            (old, new)",
          "=> {crate::ro_probe::copy(18,new);old.clone_from(new)},\n                            (old, new)")
    marker = "cells.get_mut(name).ok_or(Error::Closed)?.clone_from(text);"
    patch("native_view/lists.rs", marker, "crate::ro_probe::copy(18,text);" + marker)
    marker = "changed.insert(name.clone(), text.clone());"
    patch("native_view/lists.rs", marker, "crate::ro_probe::copy(18,text);" + marker)
    patch(arrays, "unwrap_or_else(|| value.clone())",
          "unwrap_or_else(||{if let Value::String(s)=value{crate::ro_probe::copy(8,s);}value.clone()})")
    marker = "row.locals.extend_from_slice(columns);"
    patch(view, marker, "for v in columns.iter(){if let Scalar::String(s)=v{crate::ro_probe::copy(10,s);}}" + marker)
    for index, (name, marker) in enumerate([
        ("worker.rs", "fn output(&mut self) -> Reply {"),
        (arrays, "pub(super) fn take_output(&mut self) -> Output {"),
        (view, "for (i, slot) in slots.iter().enumerate() {"),
        (view, "for (local, columns) in rows.iter().enumerate() {"),
        ("native_view/lists.rs", "for (i, (columns, key)) in source.iter().zip(&table.order).enumerate() {"),
    ], 12):
        amount = "self.changed.len()" if index < 14 else "1"
        patch(name, marker, marker + f"crate::ro_probe::add({index},{amount});")
    result = subprocess.check_output(["cargo", "build", "--release", "--locked", "--offline",
                                      "--message-format=json-render-diagnostics",
                                      "--target-dir", os.environ.get("RU_ACCEPT_TARGET", str(out.resolve() / "probe-target"))],
                                     cwd=work, text=True, encoding="utf8")
    binary, = [obj["executable"] for obj in map(json.loads, result.splitlines()) if obj.get("executable")]
    return Path(binary)


RUNS = {"trace": 5, "plain": 2, "count": 1}
SCOPE = ("planned", "collected", "painted", "styled", "layoutPasses",
         "mounted", "disposed", "moved", "sceneRowRoots")


def stats(values):
    ordered = sorted(values)
    return dict(p50=statistics.median(ordered), p95=ordered[math.ceil(len(ordered)*.95)-1],
                min=ordered[0], max=ordered[-1])


def flatten(data, prefix=""):
    for key, value in data.items():
        if isinstance(value, dict):
            yield from flatten(value, prefix + key + ".")
        elif type(value) in (int, float):
            require(math.isfinite(value) and value >= 0, key)
            yield prefix + key, value


def summary(out):
    groups = {}
    for phase, runs in RUNS.items():
        data = [json.loads(line) for line in (out / f"{phase}.jsonl").read_text(encoding="utf8").splitlines()]
        steps = 2 if phase == "count" else 4
        require(len(data) == len(SIZES)*len(CASES)*steps*runs, phase)
        for size in SIZES:
            for case in CASES:
                name = f"{size}-{case}"
                rows = [r for r in data if (r["size"], r["case"]) == (size, case)]
                require(sorted((r["run"], r["step"]) for r in rows) ==
                        [(i, j) for i in range(runs) for j in range(steps)], name)
                result = groups.setdefault(name, {})
                metrics = []
                for r in rows:
                    require(r["phase"] == phase and r["ms"] > 0 and r["pixels"] > 0, name)
                    t = r.get("trace", {})
                    if phase != "plain":
                        require(t["sceneRowRoots"] == size + int(case == "Resize" and r["step"] % 2 == 0)
                                and t["worker"]["patchEntries"] > 0 and t["worker"]["events"] > 0, name)
                        require(all(type(t[key]) is int and t[key] >= 0 for key in SCOPE), name)
                        require(all(math.isfinite(v) and v >= 0 for v in (
                            t["bridgeMs"], t["layoutMs"], t["syncMs"], t["paintMs"], t["collectMs"],
                            t["textLayoutMs"], t["worker"]["native"]["projectionNs"])), name)
                    if phase == "count":
                        vals = t["counts"]
                        require(len(vals) == 20 and all(type(v) is int and v >= 0 for v in vals), name)
                        m = dict(zip(VISITS, vals[12:]))
                        for i, field in enumerate(FIELDS):
                            m[field] = vals[2*i]
                            m[field+"Bytes"] = vals[2*i+1]
                        m["copies"] = sum(vals[:12:2])
                        m["bytes"] = sum(vals[1:12:2])
                        require(m["workerSlots"] > 0 and (case != "Dense" or m["copies"] >= size), name)
                    else:
                        m = dict(flatten(t))
                        m.update({k: r[k] for k in ("ms", "pixels", "private", "rss", "peak", "initial", "ready")})
                    metrics.append(m)
                result[phase] = {k: stats([m.get(k, 0) for m in metrics])
                                 for k in sorted(set().union(*metrics))}
                if phase == "trace":
                    result["reference"] = rows[:2]
                else:
                    for r in rows:
                        ref = result["reference"][r["step"] % 2]
                        require(ref["pixels"] == r["pixels"], name)
                        if phase == "count":
                            for k in SCOPE:
                                require(ref["trace"][k] == r["trace"][k], (name, k))
                    if phase == "count":
                        del result["reference"]
    return groups


def verify_frames(exe, probe, out):
    frames = {}
    for size in SIZES:
        def hashes(binary, label):
            rows = sample(binary, size, 0, "count", out / f"{label}-{size}.log", True)
            return [r["frame"] for r in rows]
        frames[size] = hashes(exe, "reference")
        require(frames[size] == hashes(probe, "instrumented"), size)
        require(all(a != b for a, b in zip(frames[size][::2], frames[size][1::2])), size)
    save(out / "frames.json", frames)


def baseline():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    paths = ("apps", "crates", "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain.toml")
    changes = subprocess.check_output(["git", "diff", "--binary", BASE, "--", *paths], cwd=ROOT)
    require(not git("ls-files", "--others", "--exclude-standard", "--", *paths),
            "untracked production inputs")
    sys.path.insert(0, str(HERE.parent))
    from ruvis_snapshot import LOCAL, source_revision
    require(Path(os.environ["RUVIS_PATH"]).resolve() == LOCAL.resolve(), "use vendor/ruvis")
    return dict(head=git("rev-parse", "HEAD"), renderer=source_revision(LOCAL),
                productionDiff=hashlib.sha256(changes).hexdigest())


def check_reference(reference):
    manifest = subprocess.check_output(
        ["git", "show", f"{BASE}:crates/ruvue-build/src/ruvis-snapshot.sha256"], cwd=ROOT)
    expected = "sha256:" + hashlib.sha256(manifest).hexdigest()
    before = json.loads((reference / "summary.json").read_text(encoding="utf8"))
    require(before["base"] == BASE and before["renderer"] == expected and
            before.get("productionDiff", hashlib.sha256(b"").hexdigest()) == hashlib.sha256(b"").hexdigest()
            and "head" in before, "wrong reference")
    subprocess.run(["git", "diff", "--quiet", BASE, before["head"], "--", "apps", "crates",
                    "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain.toml"], cwd=ROOT, check=True)
    for p in (HERE/"Runtime.rv", HERE/"runtime.json", reference/"frames.json"):
        require(before["hashes"][p.name] == sha(p), f"reference drift: {p.name}")
    return expected


def finish(cli, out, build, probe, reference):
    import platform
    revision = baseline()
    exe = Path(build["executable"])
    require(build["ok"] and not build["requiresVm"] and build["engine"] == "native"
            and build["hostCache"]["profile"] == "release", "release host required")
    frames = json.loads((out/"frames.json").read_text(encoding="utf8"))
    require(all(len(frames[str(n)]) == len(CASES)*2 for n in SIZES), "missing frames")
    reference_renderer = check_reference(reference)
    require(frames == json.loads((reference/"frames.json").read_text(encoding="utf8")), "frame regression")
    paths = [out/"frames.json", out/"build.json", exe.parent/"main.rs", exe.parent/"Cargo.lock",
             HERE/"Runtime.rv", HERE/"runtime.json", HERE/"runtime_profile.py", HERE/"native_dispatch.py",
             *(out/f"{phase}.jsonl" for phase in RUNS)]
    save(out/"summary.json", dict(base=BASE, platform=platform.platform(), cpu=platform.processor(),
         rustc=subprocess.check_output(["rustc", "-Vv"], text=True), host=build["hostCache"]["key"],
         hashes=dict({p.name: sha(p) for p in paths}, cli=sha(cli), host=sha(exe), probe=sha(probe)),
         referenceRenderer=reference_renderer,
         reference=sha(reference/"summary.json"), groups=summary(out), **revision))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--reference", type=Path, required=True, help="4104d206 measurement directory")
    args = parser.parse_args()
    start = baseline()
    check_reference(args.reference)
    out = args.out.resolve()
    out.mkdir(parents=True)
    build = json.loads(subprocess.check_output([args.cli.resolve(), "test", HERE/"Runtime.rv", "--release",
                       "--scenario", HERE/"runtime.json", "--engine", "native", "--json"],
                       env=dict(os.environ, RO_ROWS="100"), cwd=ROOT))
    if os.getenv("RU_ACCEPT_SLOT"):
        # A later breakdown must not depend on a live cache partition.
        exe = Path(build["executable"])
        frozen = out/"host"
        frozen.mkdir()
        for name in (exe.name, "Cargo.toml", "Cargo.lock", "main.rs", "icudtl.dat"):
            shutil.copyfile(exe.parent/name, frozen/name)
        build["executable"] = str(frozen/exe.name)
    save(out/"build.json", build)
    exe = Path(build["executable"])
    for phase, runs in RUNS.items():
        if phase == "count":
            probe = instrument(exe, out)
        measure(probe if phase == "count" else exe, out, phase, runs)
    verify_frames(exe, probe, out)
    require(start == baseline(), "changed inputs")
    finish(args.cli, out, build, probe, args.reference)


if __name__ == "__main__":
    main()
