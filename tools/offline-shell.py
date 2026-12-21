"""Verify a compiled offline Preview against fresh processes. Run from the repo root."""
import argparse
import copy
from hashlib import sha256
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess as sp
import tempfile
import threading
import time

import psutil


def encode(data):
    return json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode()


def digest(raw):
    return sha256(raw).hexdigest()


def require(condition, detail):
    if not condition:
        raise RuntimeError(str(detail)[:1000])


def run(cmd, data=None, timeout=30, env=None):
    start = time.perf_counter()
    child = sp.run(cmd, input=data, capture_output=True, timeout=timeout, env=env)
    require(not child.returncode, (cmd, child.stderr[-500:], child.stdout[:450]))
    return child.stdout, child.stderr, time.perf_counter() - start


def capture(cli, source, scenario, engine):
    cmd = [cli, "test", source, "--scenario", scenario, "--engine", engine, "--json"]
    if Path(source).stem == "AnimationJumpTS":
        cmd.extend(["--motion", "no-preference"])
    raw, err, seconds = run(cmd, timeout=900, env=dict(os.environ, RUVUE_CAPTURE_OFFLINE="1",
                                                      RUVUE_DEV_HOST="required"))
    data = json.loads(raw)
    require(not err and data["ok"] and data["engine"] == engine, (source, err))
    require(data["requiresVm"] == (engine != "native"), source)
    case = data["offline"]
    require(case["view"]["engine"] == engine, case["view"]["engine"])
    steps = json.loads(Path(scenario).read_bytes())
    require([next(iter(step)) for step in steps] ==
            [step["action"] for step in data["steps"] if step["ok"]], source)
    if Path(source).stem == "Controlled":
        require(data["steps"][-1]["semantics"]["value"] == "Ada", "controlled input")
    return Path(data["executable"]), case, dict(source=str(source), scenario=str(scenario),
        scenario_hash=digest(Path(scenario).read_bytes()), source_hash=digest(Path(source).read_bytes()),
        cache=data["hostCache"], ir_bytes=data["irBytes"], steps=len(steps), seconds=seconds)


def prepare(args, folder, report):
    engine = "native" if args.group == "rust" else args.engine
    events = Path("tools/events")
    fixtures = Path("apps/cli/tests/fixtures/rust/mixed/lazy")
    if args.group == "script":
        pairs = json.loads(Path("tools/offline-cases.json").read_bytes())
        require(len(pairs) == len(set(p[0] for p in pairs)) == 82, "fixture inventory")
    elif args.group == "mixed":
        path = folder / "App.rv"
        path.write_bytes((fixtures / "App.rv").read_bytes())
        (folder / "Panel.rv").write_bytes((fixtures / "Panel.rv").read_bytes())
        pairs = [(path, fixtures / "test.json")]
    else:
        path = folder / "Activation.rv"
        path.write_bytes((events / "Activation.rv").read_bytes())
        pairs = [(path, events / "activation.json")]
    entries = []
    for source, scenario in pairs:
        exe, case, row = capture(args.cli, source, scenario, engine)
        if entries:
            require(binary == exe and entries[0]["host"] == case["host"], ("incompatible", source))
        binary = exe
        entries.append(case)
        report["inputs"].append(row)
    if args.group == "script":
        require(sum(r["steps"] for r in report["inputs"]) == 992, "missing steps")
    if args.group in ("rust", "mixed"):
        body = path.read_text(encoding="utf8")
        path.write_text(body.replace("240px", "375px").replace("420px", "475px").replace("</window>",
                        "<text>Independent second view</text></window>").replace("#3388cc", "#881122"),
                        encoding="utf8")
        other, case, row = capture(args.cli, path, scenario, engine)
        path.write_text(body, encoding="utf8")
        require(other == binary and case["host"] == entries[0]["host"], "template caused rebuild")
        require(case["view"]["size"] != entries[0]["view"]["size"] and
                len(case["view"]["nodes"]) != len(entries[0]["view"]["nodes"]), "unchanged tree")
        entries.append(case)
        report["inputs"].append(row)
    return binary, entries


def implementation_control(cli, folder, old):
    path = folder / "Activation.rv"
    body = path.read_text(encoding="utf8")
    changed = body.replace('format!("Log {}",self.log)', 'format!("{}{}","Log ",self.log)')
    require(changed != body, "missing implementation change")
    try:
        path.write_text(changed, encoding="utf8")
        exe, new, _ = capture(cli, path, old["options"]["scenario"], "native")
        require(old["host"] != new["host"] and old["view"]["bridge"]["catalog"] ==
                new["view"]["bridge"]["catalog"], "implementation collision")
        failure = sp.run([exe, "--offline-batch"], input=encode(dict(old, generation=1)) + b"\n",
                         capture_output=True, timeout=15)
        require(failure.returncode == 2 and b"Incompatible offline host" in failure.stderr, failure)
        return new["host"]
    finally:
        path.write_text(body, encoding="utf8")


def expected(exe, frame):
    raw, err, seconds = run([exe, encode(frame["options"]).decode()], encode(frame["view"]),
                            env=dict(os.environ, RUVUE_VIEW_STDIN="1"))
    value = json.loads(raw)
    require(value.get("ok", True) and all(s["ok"] for s in value.get("steps", [])), value)
    return value, err, seconds


def sample(proc, generation):
    usage = proc.memory_info()
    ids = sorted(t.id for t in proc.threads())
    require(ids, "no thread sample")
    return dict(generation=generation, threads=len(ids), thread_ids=ids, rss=usage.rss,
                handles=proc.num_handles() if os.name == "nt" else proc.num_fds(),
                private=getattr(usage, "private", usage.rss))


def thread_growth(samples):
    # Idle Windows loader threads can retire after 30s. Keep the raw counts, but
    # never allow such a retirement to offset a newly observed worker.
    initial = set(samples[0]["thread_ids"])
    low = len(initial)
    growth = []
    for sample in samples:
        active = set(sample["thread_ids"])
        low = min(low, len(active))
        growth.append(max(len(active - initial), len(active) - low))
    return growth


def batch(exe, frames, oracle, sequence, traces, label):
    samples = []
    start = time.perf_counter()
    expected_err = bytearray()
    with tempfile.TemporaryFile() as err, sp.Popen([exe, "--offline-batch"], stdin=sp.PIPE,
                                                  stdout=sp.PIPE, stderr=err) as child:
        timed = label.startswith(("single-", "paired-"))
        proc = None if timed else psutil.Process(child.pid)
        watchdog = threading.Timer(max(45, len(sequence) * 0.5), child.kill)
        watchdog.start()
        try:
            for n, idx in enumerate(sequence, 1):
                before = time.perf_counter()
                frame = frames[idx]
                child.stdin.write(encode(dict(frame, generation=n)) + b"\n")
                child.stdin.flush()
                line = child.stdout.readline()
                if not line:
                    err.seek(0)
                    raise RuntimeError((label, n, idx, err.read()[-900:]))
                try:
                    row = json.loads(line)
                except ValueError as error:
                    raise RuntimeError(f"Unexpected stdout from case {idx}: {line[:160]!r}") from error
                require(row["closed"] and row["generation"] == n and row["pid"] == child.pid
                        and row["engine"] == frame["view"]["engine"], row)
                stats = row["resources"]
                vm = int(row["engine"] != "native")
                require(stats["vm_created"] == stats["vm_dropped"] == vm, (idx, stats))
                require(row["result"] == oracle[idx][0], (idx, row["result"], oracle[idx][0]))
                expected_err.extend(oracle[idx][1])
                row.update(case=idx, order=label, seconds=time.perf_counter() - before)
                traces.write(encode(row) + b"\n")
                if proc is not None and (n % 100 == 0 or n == len(sequence)):
                    samples.append(sample(proc, n))
                    require(not proc.children(), "unexpected child of preview")
            child.stdin.close()
            require(child.wait(timeout=10) == 0 and not child.stdout.read(), "extra output or failure")
            err.seek(0)
            require(err.read() == expected_err, "stderr mismatch")
        finally:
            watchdog.cancel()
            if child.poll() is None:
                child.kill()
    return dict(label=label, pid=child.pid, count=len(sequence),
                seconds=time.perf_counter() - start, samples=samples)


def churn(exe, frame, traces):
    # Deliberately different data, identifiers and valid handler names on each mount.
    # Keep the allocated live set to a single case on the host.
    frames = []
    for i in range(180):
        case = copy.deepcopy(frame)
        view = case["view"]
        bindings = view["nodes"][1]["bindings"]
        name = bindings["standard"][0][1]
        key = "listener" + str(i) + "x" * 2048
        view["script"] = view["script"].replace(name, key)
        view["script"] += "\n// fixture " + str(i) + "a" * 100000
        view["script"] += "\nif(globalThis.__prior)throw Error('stale VM');globalThis.__prior=true;"
        view["script"] += "new Promise(()=>{}); void 0;"
        bindings["standard"][0][1] = key
        bindings["element_id"] = [False, "elem" + key]
        view["title"] = key
        frames.append(case)
    oracle = [expected(exe, case) for case in frames]
    require(all(item[0] == oracle[0][0] for item in oracle), "changed fixture behavior")
    row = batch(exe, frames, oracle, list(range(len(frames))), traces, "dynamic")
    row["source_bytes"] = sum(len(f["view"]["script"].encode()) for f in frames)
    require(row["source_bytes"] > 16 << 20, "insufficient source churn")
    return row


def failures(exe, frame):
    tests = {}
    for name, key in (("engine", "engine"), ("mode", "mode"), ("renderer", "renderer")):
        bad = copy.deepcopy(frame)
        bad["view"][key] = "invalid"
        tests[name] = bad
    if frame["view"]["engine"] == "native":
        bad = copy.deepcopy(frame)
        bad["view"]["bridge"]["catalog"] = "invalid"
        tests["catalog"] = bad
    if frame["view"].get("script"):
        for name, text in (("setup", "throw Error('bad setup')"),
                           ("interrupt", "while (true) {}"),
                           ("jobs", "function spin(){Promise.resolve().then(spin)} spin();"),
                           ("unmount", "\nglobalThis.__rvDisposeSession=()=>{throw Error('bad cleanup')};void 0;")):
            bad = copy.deepcopy(frame)
            bad["view"]["script"] = text if name == "setup" else bad["view"]["script"] + text
            tests[name] = bad
    tests["host"] = dict(frame, host="unrelated")
    tests["scenario"] = dict(frame, options=dict(command="test", scenario="missing-script-test.json"))
    results = {}
    for name, case in dict(tests, corrupt=None).items():
        data = (encode(dict(case, generation=1)) if case else b"{") + b"\n" + encode(dict(frame, generation=2)) + b"\n"
        child = sp.run([exe, "--offline-batch"], input=data, capture_output=True, timeout=15)
        require(child.returncode == 2 and not child.stdout and child.stderr, (name, child.returncode, child.stdout))
        if name == "unmount":
            require(b"bad cleanup" in child.stderr, child.stderr)
        results[name] = child.stderr.decode(errors="replace")[-300:]
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--group", choices=("rust", "script", "mixed"), default="rust")
    parser.add_argument("--engine", choices=("v8", "quickjs"), default="v8")
    parser.add_argument("--count", type=int, default=1000)
    parser.add_argument("--out", type=Path, default=Path("target/offline"))
    args = parser.parse_args()
    root = args.out / (args.group if args.group == "rust" else args.group + "-" + args.engine)
    root.mkdir(exist_ok=True, parents=True)
    require(os.environ.get("RUVIS_PATH"), "Set RUVIS_PATH to a pinned checkout")
    report = dict(status="running", inputs=[], runs=[],
                  platform=run(["rustc", "-vV"])[0].decode(),
                  renderer=run(["git","-C",os.environ["RUVIS_PATH"],"rev-parse","HEAD"])[0].decode().strip(),
                  git=run(["git", "rev-parse", "HEAD"])[0].decode().strip(),
                  lock=digest(Path("Cargo.lock").read_bytes()), cli=digest(args.cli.read_bytes()))
    begin = time.perf_counter()
    try:
        exe, frames = prepare(args, root, report)
        report.update(binary=digest(exe.read_bytes()), preparation=time.perf_counter() - begin)
        require(args.count >= len(frames), "need at least one run of each sample")
        for frame, row in zip(frames, report["inputs"], strict=True):
            row["hash"] = digest(encode(frame))
        (root / "pack.json").write_bytes(encode(frames))
        oracle = [expected(exe, f) for f in frames]
        report["failures"] = failures(exe, frames[0])
        with (root / "trace.jsonl").open("wb") as trace:
            def replay(order, label):
                item = batch(exe, frames, oracle, order, trace, label)
                report["runs"].append(item)
                print(label, len(order), round(item["seconds"], 3), flush=True)
                return item["seconds"]

            replay([0, len(frames) - 1, 0], "ABA")
            if args.group == "rust":
                renders = [dict(frame, options=dict(command="render", output=str(root / f"sample-{i}.png")))
                           for i, frame in enumerate(frames)]
                pixels = [expected(exe, f) for f in renders]
                paths = [Path(f["options"]["output"]) for f in renders]
                reference = [digest(p.read_bytes()) for p in paths]
                require(len(set(reference)) == len(renders), "identical visual variants")
                for file in paths:
                    file.unlink()
                batch(exe, renders, pixels, [0, 1, 0], trace, "render")
                require([digest(p.read_bytes()) for p in paths] == reference, "frame mismatch")
                report["renders"] = reference
            if args.group == "script":
                report["churn"] = churn(exe, frames[0], trace)
            for label in ("forward", "reverse", "seed42"):
                order = list(range(len(frames)))
                if label == "reverse":
                    order.reverse()
                elif label == "seed42":
                    random.Random(42).shuffle(order)
                replay([order[i % len(order)] for i in range(args.count)], label)
            fresh, warm = [], []
            order = list(range(len(frames))) * max(1, 12 // len(frames))
            for trial in range(3):
                start = time.perf_counter()
                for idx in order:
                    # Same admission, VM creation, teardown, validation and reporting on both sides.
                    batch(exe, frames, oracle, [idx], trace, f"single-{trial}")
                fresh.append(time.perf_counter() - start)
                warm.append(replay(order, f"paired-{trial}"))
            report["timing"] = dict(count=len(order), fresh=fresh, batch=warm,
                                    medians=[median(fresh), median(warm)])
        require(digest(exe.read_bytes()) == report["binary"], "host changed during replay")
        if args.group == "rust":
            report["implementation_control"] = implementation_control(args.cli, root, frames[0])
        for item in report["runs"][1:4]:
            samples = item["samples"]
            if args.count >= 1000:
                require(len(samples) >= 10, "missing samples")
                for k, limit in (("threads", 2), ("handles", 8), ("private", 32 << 20), ("rss", 48 << 20)):
                    series = thread_growth(samples) if k == "threads" else [s[k] for s in samples]
                    if k == "threads":
                        item["thread_growth"] = series
                    require(max(series) - min(series) <= limit, (k, series))
                    # Compare post-warm-up windows. Ignore one-off sampling spikes.
                    drift = median(series[-3:]) - median(series[3:6])
                    item.setdefault("drift", {})[k] = drift
                    require(drift <= {"threads": 1, "handles": 2, "private": 8 << 20,
                                      "rss": 12 << 20}[k], ("growth", k, series))
        require(report["git"] == run(["git", "rev-parse", "HEAD"])[0].decode().strip(), "revision changed")
        report["status"] = "measured" if args.count >= 1000 else "smoke"
    except BaseException as error:
        report.update(status="failed", error=str(error))
        raise
    finally:
        report["elapsed"] = time.perf_counter() - begin
        (root / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")


if __name__ == "__main__":
    main()
