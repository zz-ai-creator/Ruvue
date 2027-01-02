"""Verify a compiled offline Preview against fresh processes. Run from the repo root."""
import argparse
import copy
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess as sp
import time

from ruvis_snapshot import source_revision
from offline_batch import batch, digest, encode, expected, require, run, thread_growth


def capture(cli, source, scenario):
    cmd = [cli, "test", source, "--scenario", scenario, "--json"]
    if Path(source).stem == "AnimationJump":
        cmd.extend(["--motion", "no-preference"])
    raw, err, seconds = run(cmd, timeout=900, env=dict(os.environ, RUVUE_CAPTURE_OFFLINE="1",
                                                      RUVUE_DEV_HOST="required"))
    data = json.loads(raw)
    require(not err and data["ok"] and data["engine"] == "native", (source, err))
    require(data["requiresVm"] is False, source)
    case = data["offline"]
    require(case["view"]["engine"] == "native", case["view"]["engine"])
    steps = json.loads(Path(scenario).read_bytes())
    require([next(iter(step)) for step in steps] ==
            [step["action"] for step in data["steps"] if step["ok"]], source)
    if Path(source).stem == "Controlled":
        require(data["steps"][-1]["semantics"]["value"] == "Ada", "controlled input")
    return Path(data["executable"]), case, dict(source=str(source), scenario=str(scenario),
        scenario_hash=digest(Path(scenario).read_bytes()), source_hash=digest(Path(source).read_bytes()),
        cache=data["hostCache"], ir_bytes=data["irBytes"], steps=len(steps), seconds=seconds)


def prepare(args, folder, report):
    events = Path("tools/events")
    path = folder / "Activation.rv"
    path.write_bytes((events / "Activation.rv").read_bytes())
    scenario = events / "activation.json"
    binary, first, row = capture(args.cli, path, scenario)
    entries = [first]
    report["inputs"].append(row)
    body = path.read_text(encoding="utf8")
    path.write_text(body.replace("240px", "375px").replace("420px", "475px").replace("</template>",
                    "<text>Independent second view</text></template>").replace("#3388cc", "#881122"),
                    encoding="utf8")
    other, case, row = capture(args.cli, path, scenario)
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
        exe, new, _ = capture(cli, path, old["options"]["scenario"])
        require(old["host"] != new["host"] and old["view"]["bridge"]["catalog"] ==
                new["view"]["bridge"]["catalog"], "implementation collision")
        failure = sp.run([exe, "--offline-batch"], input=encode(dict(old, generation=1)) + b"\n",
                         capture_output=True, timeout=15)
        require(failure.returncode == 2 and b"Incompatible offline host" in failure.stderr, failure)
        return new["host"]
    finally:
        path.write_text(body, encoding="utf8")


def inventory(cli, trace):
    cases = json.loads(Path("tools/offline-cases.json").read_bytes())
    require(len(cases) == len({p for p, _ in cases}) == 82, "fixture inventory")
    count = 0
    for source, scenario in cases:
        exe, frame, record = capture(cli, source, scenario)
        reference = expected(exe, frame)
        batch(exe, [frame], [reference], [0, 0], trace, "test")
        count += record["steps"]
    require(count == 995, "incomplete scenario inventory")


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
    tests["host"] = dict(frame, host="unrelated")
    tests["scenario"] = dict(frame, options=dict(command="test", scenario="missing-scenario.json"))
    results = {}
    for name, case in dict(tests, corrupt=None).items():
        data = (encode(dict(case, generation=1)) if case else b"{") + b"\n" + encode(dict(frame, generation=2)) + b"\n"
        child = sp.run([exe, "--offline-batch"], input=data, capture_output=True, timeout=15)
        require(child.returncode == 2 and not child.stdout and child.stderr, (name, child.returncode, child.stdout))
        results[name] = child.stderr.decode(errors="replace")[-300:]
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--inventory", action="store_true", help="Replay all native application fixtures")
    parser.add_argument("--count", type=int, default=1000)
    parser.add_argument("--out", type=Path, default=Path("target/offline"))
    args = parser.parse_args()
    root = args.out / "rust"
    root.mkdir(exist_ok=True, parents=True)
    require(os.environ.get("RUVIS_PATH"), "Set RUVIS_PATH to a pinned checkout")
    report = dict(status="running", inputs=[], runs=[],
                  platform=run(["rustc", "-vV"])[0].decode(),
                  renderer=source_revision(Path(os.environ["RUVIS_PATH"])),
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
            for label in ("forward", "reverse", "seed42"):
                order = list(range(len(frames)))
                if label == "reverse":
                    order.reverse()
                sequence = [order[i % len(order)] for i in range(args.count)]
                if label == "seed42":
                    random.Random(42).shuffle(sequence)
                replay(sequence, label)
            fresh, warm = [], []
            order = list(range(len(frames))) * max(1, 12 // len(frames))
            for trial in range(3):
                start = time.perf_counter()
                for idx in order:
                    # Same admission, mount, teardown, validation and reporting on both sides.
                    batch(exe, frames, oracle, [idx], trace, f"single-{trial}")
                fresh.append(time.perf_counter() - start)
                warm.append(replay(order, f"paired-{trial}"))
            report["timing"] = dict(count=len(order), fresh=fresh, batch=warm,
                                    medians=[median(fresh), median(warm)])
        require(digest(exe.read_bytes()) == report["binary"], "host changed during replay")
        if args.inventory:
            with (root / "inventory.jsonl").open("wb") as audit:
                inventory(args.cli, audit)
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
        require(report["renderer"] == source_revision(Path(os.environ["RUVIS_PATH"])), "renderer changed")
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
