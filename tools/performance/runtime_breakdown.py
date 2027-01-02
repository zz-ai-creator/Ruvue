"""Analyze Runtime.rv batches and time an isolated copy of the generated host."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import runtime_profile as profile

from native_dispatch import replace_once
from runtime_profile import (CASES, FIELDS, SCOPE, SIZES, VISITS, require, sample,
                             save, sha, stats)

STAGES = ("view", "nodes", "order", "apply", "standard")


def instrument(main):
    main += """
static AUDIT: [std::sync::atomic::AtomicU64;5] =
    [const { std::sync::atomic::AtomicU64::new(0) };5];
fn audit_take() -> [u64;5] {
    std::array::from_fn(|i| AUDIT[i].swap(0,std::sync::atomic::Ordering::Relaxed))
}
"""
    for i, (begin, end) in enumerate([
        ("self.sync_view(scene, model, sampled.filter", "self.popover_autofocus(scene)?;"),
        ("for (ordinal,mut d) in desired.into_iter().enumerate() {", "self.apply_child_order(scene, orders)?;"),
        ("self.apply_child_order(scene, orders)?;", "// Preserve the original keyed editor notification order"),
        ("self.editors.sort_unstable();", "for style in extras {"),
        ("self.sync_standard(scene,model)?;", "// @surface_sync"),
    ]):
        main = replace_once(main, begin, f"let audit{i}=std::time::Instant::now();\n" + begin)
        main = replace_once(main, end, f"AUDIT[{i}].fetch_add(audit{i}.elapsed().as_nanos() as u64,"
                            "std::sync::atomic::Ordering::Relaxed);\n" + end)
    marker = 'data["worker"] = json!({'
    main = replace_once(main, marker, 'data["auditNs"]=json!(audit_take());\n' + marker)
    reset = "fn reset_trace(&mut self) {"
    return replace_once(main, reset, reset + "audit_take();")


def build(out, host, target):
    work = out / "stages"
    work.mkdir()
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copyfile(host / name, work / name)
    (work / "main.rs").write_text(instrument((host / "main.rs").read_text(encoding="utf8")), encoding="utf8")
    result = subprocess.check_output(["cargo", "build", "--release", "--locked", "--offline",
                                      "--message-format=json-render-diagnostics", "--target-dir", str(target)],
                                     cwd=work, text=True, encoding="utf8")
    exe, = [Path(x["executable"]) for x in map(json.loads, result.splitlines()) if x.get("executable")]
    dest = work / exe.name
    shutil.copyfile(exe, dest)
    shutil.copyfile(host / "icudtl.dat", work / "icudtl.dat")
    return dest


def inputs(out):
    meta = json.loads((out / "summary.json").read_text(encoding="utf8"))
    host = Path(json.loads((out / "build.json").read_text(encoding="utf8"))["executable"])
    for k, value in profile.baseline().items():
        require(meta[k] == value, f"source drift: {k}")
    for name, path in [("build.json", out / "build.json"),
                       *[(k, profile.HERE / k) for k in
                         ("Runtime.rv", "runtime.json", "runtime_profile.py", "native_dispatch.py")],
                       ("host", host), ("main.rs", host.parent / "main.rs"),
                       ("Cargo.lock", host.parent / "Cargo.lock"), ("frames.json", out / "frames.json"),
                       *[(f"{k}.jsonl", out / f"{k}.jsonl") for k in ("trace", "count", "plain")]]:
        require(meta["hashes"][name] == sha(path), name)
    return meta, host, sha(out / "summary.json"), sha(Path(__file__)), sha(host.parent / "Cargo.toml")


def load_rows(out):
    rows = {p: [json.loads(line) for line in (out / f"{p}.jsonl").read_text(encoding="utf8").splitlines()]
            for p in ("plain", "count", "trace")}
    for phase, data in rows.items():
        runs, steps = (1, 2) if phase == "count" else (5, 4)
        expected = [(size, case, run, step) for size in SIZES for case in sorted(CASES)
                    for run in range(runs) for step in range(steps)]
        require(sorted((r["size"], r["case"], r["run"], r["step"]) for r in data) == expected
                and all(r["phase"] == phase for r in data), f"rerun capture for {phase}")
    return rows


def analyze(out, target):
    before = inputs(out)
    meta, host, summary_hash, script_hash, manifest_hash = before
    frames = json.loads((out / "frames.json").read_text(encoding="utf8"))
    rows = load_rows(out)
    exe = build(out, host.parent, target)
    require(sha(exe.parent / "Cargo.toml") == manifest_hash, "manifest drift")
    binary_hash = sha(exe)
    rows["audit"] = []
    for size in SIZES:
        check = sample(exe, size, 0, "count", out / f"check-{size}.log", True)
        require([r["frame"] for r in check] == frames[str(size)], size)
        for run in range(5):
            rows["audit"].extend(sample(exe, size, run, "trace", out / f"audit-{size}-{run}.log"))
    save(out / "stages.json", rows["audit"])
    result = summarize(rows)
    require(inputs(out) == before and sha(exe) == binary_hash, "audit inputs changed")
    save(out / "breakdown.json", dict(head=meta["head"], renderer=meta["renderer"],
         probe=binary_hash, script=script_hash, summary=summary_hash, manifest=manifest_hash,
         stages=sha(out / "stages.json"), groups=result))


def summarize(rows):
    result = {}
    for size in SIZES:
        for case in CASES:
            for step in ([0, 1] if case == "Resize" else [None]):
                name = f"{size}-" + (case if step is None else ("Insert", "Remove")[step])
                group = result[name] = {}
                refs = {}
                for phase in ("trace", "plain", "count", "audit"):
                    batch = [r for r in rows[phase] if r["case"] == case and r["size"] == size
                             and (step is None or r["step"] % 2 == step)]
                    runs = 1 if phase == "count" else 5
                    steps = 2 if phase == "count" else 4
                    require(sorted((r["run"], r["step"]) for r in batch) ==
                            [(i, j) for i in range(runs) for j in range(steps)
                             if step is None or j % 2 == step], name)
                    records = []
                    for r in batch:
                        t = r.get("trace", {})
                        ref = refs.setdefault(r["step"] % 2, r)
                        require(ref["pixels"] == r["pixels"], name)
                        if phase != "plain":
                            require(all(ref["trace"][k] == t[k] for k in SCOPE), name)
                        if phase == "plain":
                            record = {k: r[k] for k in ("ms", "private", "initial", "peak", "pixels")}
                        elif phase == "count":
                            c = t["counts"]
                            record = dict(zip(VISITS, c[12:], strict=True))
                            for i, field in enumerate(FIELDS):
                                record[field], record[field+"Bytes"] = c[2*i:2*i+2]
                            record.update(copies=sum(c[:12:2]), bytes=sum(c[1:12:2]))
                        elif phase == "audit":
                            record = dict(zip(STAGES, (n / 1e6 for n in t["auditNs"]), strict=True))
                            require(record["view"] >= record["nodes"] + record["order"] + record["apply"]
                                    and record["nodes"] > 0, name)
                        else:
                            w = t["worker"]
                            record = {k: v for k, v in t.items() if type(v) in (float, int)}
                            record.update({k: v for k, v in w.items() if type(v) in (float, int)})
                            record.update(w["native"])
                        records.append(record)
                    group[phase] = {k: stats([m[k] for m in records]) for k in records[0]}
    return result


if __name__ == "__main__":
    if sys.argv[1:2] == ["capture"]:
        del sys.argv[1]
        profile.RUNS["plain"] = 5
        profile.main()
        sys.exit(0)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    analyze(args.out.resolve(), Path(os.environ.get("RU_ACCEPT_TARGET", args.out.resolve() / "stage-target")))
