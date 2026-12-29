"""Pair a normal prepared Rust host with a test-only fixed-height scene projection."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
from threading import Timer

import psutil

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "apps/cli/tests/fixtures/rust/viewport"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(cli, out, renderer):
    app = out / "fixture"
    src = app / "src"
    src.mkdir(parents=True, exist_ok=True)
    for name in ("Static.rv", "StaticRow.rv"):
        shutil.copyfile(FIXTURE / name, src / name)
    (src / "main.rs").write_text("ruvue::prepared!();\nfn main() { run() }\n")
    manifest = app / "Cargo.toml"
    manifest.write_text(f'''[workspace]
[package]
name = "window-probe"
version = "0.0.0"
edition = "2024"
publish = false
[package.metadata.ruvue]
entry = "src/Static.rv"
renderer.backend = "{renderer}"
[package.metadata.ruvue.runtime]
engine = "native"
[features]
default = ["dynamic-view"]
dynamic-view = []
gpu = ["ruvue/gpu"]
[dependencies]
ruvue = {{path = "{(ROOT / "crates/ruvue").as_posix()}", default-features = false}}
''', encoding="utf8")
    shutil.copyfile(ROOT / "Cargo.lock", app / "Cargo.lock")
    result = subprocess.check_output([cli, "prepare", "--manifest-path", manifest, "--json"])
    (out / "prepared.json").write_bytes(result)
    info = json.loads(result)
    assert info["ok"] and info["behavior"] == "rust" and info["engine"] == "native"
    assert not info["requiresVm"] and not info["diagnostics"]
    # Keep the generated worker, document validation, styles and projection intact.
    # Swap only the desktop entry point in this private copy.
    # app.rs selects the static or dynamic source. Both profiles need the
    # dynamic worker and document for this projection comparison.
    path = app / "target/ruvue/dynamic.rs"
    generated = path.read_text(encoding="utf8")
    hook = "pub(super) fn run() { main() }"
    assert generated.count(hook) == 1 and "let mut scene = scene_for_template(size);" in generated
    path.write_text(generated.replace(hook, """
mod experiment {
    use super::*;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/experiment.rs"));
}
pub(super) fn run() { install().unwrap(); experiment::run(); }
"""), encoding="utf8")
    shutil.copyfile(ROOT / "tools/rust-window.rs", src / "experiment.rs")
    return manifest


def build(manifest, profile, gpu=False):
    cmd = ["cargo", "build", "--manifest-path", manifest, "--locked", "--message-format=json-render-diagnostics"]
    if gpu:
        cmd.extend(["--features", "gpu"])
    if profile == "release":
        cmd.append("--release")
    output = subprocess.check_output(cmd, cwd=manifest.parent)
    built = [json.loads(line) for line in output.splitlines()]
    return next(Path(it["executable"]) for it in built if it.get("executable")
                and it["target"]["name"] == "window-probe")

def sequence(n, verify):
    # Absolute logical targets are sent as wheel deltas by the host.
    end = max(n - 10, 0) * 24
    if verify:
        if n <= 10:
            return [("edge", {"scroll": 100}), ("idle", {"stop": True})]
        mid = n // 2
        return sequence(n, False)[:12] + [
            ("partial", {"scroll": 1}), ("aligned", {"scroll": 24}),
            ("fraction", {"scroll": 25.5}), ("rename", {"change": True}),
            ("last", {"scroll": end}), ("back", {"scroll": 25.5}),
            ("prepend", {"change": True, "anchor": 49.5}),
            ("delete", {"change": True}),
            ("middle", {"scroll": mid * 24 + 1.5}),
            ("reverse", {"change": True, "anchor": (n - mid - 1) * 24 + 1.5}),
            ("idle", {"stop": True}), ("return", {"scroll": 0}),
            ("clear", {"change": True}), ("refill", {"change": True}),
            ("empty", {"change": True})]
    # Alternate 1 px, partial and whole rows. Include non-overlapping jumps.
    cycle = [("small", {"scroll": y}) for y in (1, 24, 48, 49, 71, 72)]
    cycle += [("jump", {"scroll": end // 2}), ("jump", {"scroll": end}),
              ("small", {"scroll": end - 1}), ("small", {"scroll": end - 24}),
              ("return", {"scroll": 0}), ("idle", {"stop": True})]
    return cycle * 5 + [(name, {"change": True})
                        for name in ("rename", "prepend", "delete", "reverse", "clear")]


def memory(process):
    mem = process.memory_info()
    return {k: getattr(mem, k) for k in ("rss", "private", "peak_wset", "peak_pagefile") if hasattr(mem, k)}


def sample(exe, n, mode, verify=False, scale=1, theme="light"):
    args = [exe, mode, str(scale), theme, "verify" if verify else "time"]
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          env=dict(os.environ, RUVUE_STATIC_ROWS=str(n))) as proc:
        watch = Timer(180, proc.kill)
        watch.start()
        try:
            metrics = psutil.Process(proc.pid)
            samples = []
            for name, op in [("startup", None), *sequence(n, verify)]:
                if op is not None:
                    proc.stdin.write(json.dumps(op).encode() + b"\n")
                    proc.stdin.flush()
                line = proc.stdout.readline()
                if not line:
                    raise RuntimeError((args, n, name, proc.poll()))
                row = json.loads(line)
                row.update(op=name, command=op)
                if name in ("startup", "clear", "idle"):
                    row["memory"] = memory(metrics)
                samples.append(row)
            proc.stdin.write(b'{"drop":true}\n')
            proc.stdin.flush()
            assert json.loads(proc.stdout.readline())["dropped"]
            released = memory(metrics)
            proc.stdin.close()
            assert proc.wait(timeout=10) == 0
        finally:
            watch.cancel()
            if proc.poll() is None:
                proc.kill()
    return dict(samples=samples, released=released, mode=mode, n=n, scale=scale, theme=theme)


def save(path, data):
    path.write_text(json.dumps(data, indent=2), encoding="utf8")


def check(exe, path, n, scale, theme):
    arms = []
    for mode in ("full", "window"):
        data = sample(exe, n, mode, True, scale, theme)
        save(path / f"verify-{n}-{scale}-{theme}-{mode}.json", data)
        arms.append(data["samples"])
    for a, b in zip(*arms, strict=True):
        name = a["op"]
        for field in ("items", "logical", "created", "range", "frame"):
            if a[field] != b[field]:
                raise AssertionError((n, scale, theme, name, field, a[field], b[field]))
        assert a["rows"] == a["items"] and b["rows"] <= 11
        assert b["range"][1] == max(0, b["items"] - 10) * 24
        if name == "idle":
            assert b["painted"] == a["painted"] == 0
        if a["command"] and "scroll" in a["command"]:
            assert b["range"][0] == min(b["range"][1], a["command"]["scroll"])
    if n <= 10:
        return
    assert arms[0][0]["rows"] > 11
    by_name = {r["op"]: r for r in arms[1]}
    assert by_name["startup"]["rows"] == 10 and by_name["fraction"]["rows"] == 11
    for op, top, first in [("rename", 25.5, "Updated"), ("prepend", 49.5, "Updated"),
                           ("delete", 49.5, "Row 3"), ("last", (n - 10) * 24, f"Row {n-9}"),
                           ("return", 0, "Last"), ("refill", 0, "Row 1")]:
        row = by_name[op]
        assert row["range"][0] == top and row["frame"]["text"][1][0] == first, (op, row)
    assert by_name["last"]["frame"]["text"][-1][0] == "Last"
    assert by_name["fraction"]["frame"] != by_name["rename"]["frame"]
    assert by_name["middle"]["frame"]["text"][1][0] == by_name["reverse"]["frame"]["text"][1][0]
    assert by_name["idle"]["frame"] == by_name["reverse"]["frame"]
    assert by_name["clear"]["rows"] == by_name["empty"]["rows"] == 0
    assert by_name["refill"]["rows"] == 10
    assert by_name["back"]["created"] == n
    assert by_name["clear"]["created"] == n + 1
    assert by_name["refill"]["created"] == n + 11


def pair(values):
    return [statistics.median(values), sorted(values)[(95 * len(values) - 1) // 100]]


def measure(exe, path, n, repeat):
    groups = {}
    for turn in range(repeat):
        for mode in ("full", "window")[::(-1 if turn % 2 else 1)]:
            data = sample(exe, n, mode)
            save(path / f"time-{n}-{turn}-{mode}.json", data)
            for row in data["samples"]:
                op = row["op"]
                stats = groups.setdefault((mode, op), {})
                if op in ("small", "jump", "return"):
                    assert row["logical"] == row["created"] == n and row["painted"] > 0
                    assert row["range"][0] == row["command"]["scroll"]
                if op == "clear":
                    assert row["rows"] == row["logical"] == row["items"] == 0
                    assert row["mounted"] == row["disposed"]
                for k, v in {**row, **row.get("memory", {})}.items():
                    if isinstance(v, (int, float)):
                        stats.setdefault(k, []).append(v)
            groups.setdefault((mode, "drop"), {})
            for k, v in data["released"].items():
                groups[mode, "drop"].setdefault(k, []).append(v)
    save(path / f"summary-{n}.json", [
        dict(mode=mode, op=op, count=len(next(iter(stats.values()))),
             **{k: pair(v) for k, v in stats.items()})
        for (mode, op), stats in groups.items()])


def desktop(exe, path, backend):
    n = 10000
    frames = {}
    expected = [0] + [op["scroll"] for _, op in sequence(n, False) if "scroll" in op]
    for mode in ("full", "window"):
        data = subprocess.check_output([exe, mode, "1", "light", backend], timeout=120,
                                       env=dict(os.environ, RUVUE_STATIC_ROWS=str(n)))
        rows = [json.loads(line) for line in data.splitlines()]
        save(path / f"{backend}-{mode}.json", rows)
        assert [r["top"] for r in rows] == expected
        frames[mode] = [r.get("frame") for r in rows]
        if backend == "gpu":
            assert all(isinstance(r["renderer"], str) and r["renderer"].strip()
                       and not r["fallback"] for r in rows)
        print(backend, mode, pair([r["presentMs"] for r in rows[1:]]), flush=True)
    if backend == "software":
        assert frames["full"] == frames["window"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--profiles", nargs="+", choices=["debug", "release"], default=["debug", "release"])
    parser.add_argument("--repeat", type=int, default=5)
    parser.add_argument("--desktop", action="store_true", help="also exercise native window presentation")
    parser.add_argument("--renderer", choices=["software", "gpu"], default="software",
                        help="renderer for --desktop")
    args = parser.parse_args()
    if args.renderer == "gpu" and (not args.desktop or os.name != "nt"):
        parser.error("GPU presentation requires --desktop on Windows")
    if not __debug__ or args.repeat < 0:
        parser.error("requires Python assertions and a non-negative repeat count")
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    cli = args.cli.resolve()
    manifest = prepare(cli, out, args.renderer)
    for profile in args.profiles:
        path = out / profile
        path.mkdir(exist_ok=True)
        exe = build(manifest, profile, args.renderer == "gpu")
        save(path / "identity.json", dict(cli=digest(cli), host=digest(exe), profile=profile, renderer=args.renderer,
             lock=digest(manifest.with_name("Cargo.lock")), source=digest(manifest.parent / "target/ruvue/dynamic.rs"),
             rustc=subprocess.check_output(["rustc", "-Vv"], text=True)))
        for size in (0, 10, 1000, 10000):
            for scale, theme in ((1, "light"), (2, "dark")):
                check(exe, path, size, scale, theme)
            print(profile, size, "verified", flush=True)
        if args.repeat:
            for size in (1000, 10000):
                measure(exe, path, size, args.repeat)
                print(profile, size, "measured", flush=True)
        if args.desktop:
            desktop(exe, path, args.renderer)


if __name__ == "__main__":
    main()
