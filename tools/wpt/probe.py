"""Incremental WPT compatibility gate. Execute only the reviewed, hash-pinned inputs."""
import argparse
from evidence import assess
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from offline_batch import batch, require, run

OUT = ROOT / "target" / "wpt"
LOCK = json.loads((HERE / "manifest.json").read_bytes())


def load(entry, fetch):
    name = entry["path"]
    path = OUT / "upstream" / name
    if not path.exists() and fetch:
        url = f"https://raw.githubusercontent.com/web-platform-tests/wpt/{LOCK['revision']}/{name}"
        data = subprocess.check_output(["curl", "-fsSL", "--proto", "=https", "--max-time",
                                        "60", "--retry", "2", url])
        require(hashlib.sha256(data).hexdigest() == entry["sha256"], name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == entry["sha256"], name)
    return data.decode("utf-8")


def capture(cli, engine, fixture):
    scenario = OUT / ("setup-" + engine + ".json")
    scenario.write_bytes(b'[{"click":"Run"},{"advanceMs":20},{"advanceMs":300},{"inspect":"Report"}]')
    raw, err, seconds = run([cli, "test", fixture, "--scenario", scenario,
                             "--engine", engine, "--json"], timeout=900,
                            env=dict(os.environ, RUVUE_DEV_ROOT=str(ROOT),
                                     RUVUE_DEV_HOST="required", RUVUE_CAPTURE_OFFLINE="1"))
    data = json.loads(raw)
    require(data["ok"] and data["engine"] == engine and data["requiresVm"] and not err,
            (data.get("diagnostics"), err))
    require("offline" in data, "WPT capture requires a debug CLI with offline frame capture")
    return data, seconds


def frame(base, harness, source, helper=""):
    # Only replace the fixture's data literal. Keep the CLI-produced binding code intact.
    script = base["view"]["script"]
    marker = '"__WPT_INPUT__"'
    require(script.count(marker) == 1, "unexpected probe template")
    payload = json.dumps([harness, helper, source], ensure_ascii=False)
    script = script.replace(marker, json.dumps(payload))
    return dict(base, view=dict(base["view"], script=script))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--fetch", action="store_true")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--engine", choices=["v8", "quickjs"], default="v8")
    parser.add_argument("--fresh", action="store_true", help="also time one process per input")
    parser.add_argument("--group", choices=("events", "element", "inline", "canvas"),
                        action="append", help="Limit upstream files. Always run host and lifecycle controls.")
    args = parser.parse_args()
    require(args.rounds >= 1, "positive rounds required")
    OUT.mkdir(parents=True, exist_ok=True)
    totals = {"events": 57, "element": 6, "inline": 126, "canvas": 30}
    groups = sorted(set(args.group or totals))
    files = LOCK["files"]
    require(len({e["path"] for e in files}) == len(files), "duplicate WPT path")
    require(all(e["mode"] in (*totals, "helper", "harness", "blocked") for e in files),
            "unknown WPT group")
    for group, minimum in totals.items():
        require(sum(e["tests"] for e in files if e["mode"] == group) >= minimum,
                ("WPT baseline reduced", group))
    inputs = {e["path"]: load(e, args.fetch) for e in files
              if e["mode"] in groups or e["mode"] == "harness"
              or (e["mode"] == "helper" and "canvas" in groups)}
    cli = args.cli.resolve()
    data, setup = capture(cli, args.engine, HERE / "Probe.rv")
    for fixture, scenario in [("GlobalsTS.rv", "globals.json"), ("Scopes.rv", "scopes.json")]:
        raw, err, _ = run([cli, "test", HERE / fixture, "--scenario", HERE / scenario,
                           "--engine", args.engine, "--json"], timeout=900,
                          env=dict(os.environ, RUVUE_DEV_ROOT=str(ROOT), RUVUE_DEV_HOST="required"))
        check = json.loads(raw)
        require(check["ok"] and check["engine"] == args.engine and check["requiresVm"] and not err,
                (fixture, check["diagnostics"], err))
    harness = inputs["resources/testharness.js"]
    frames, blocked, expected = {}, [], {}
    for entry in LOCK["files"]:
        name, kind = entry["path"], entry["mode"]
        if kind == "blocked":
            blocked.append(name)
            continue
        if kind not in groups:
            continue
        source = inputs[name]
        if kind in ("inline", "canvas", "element"):
            source, = re.findall(r"<script>(.*?)</script>", source, re.S)
        else:
            require(kind == "events" and "META: script=" not in source, name)
        helper = inputs["html/canvas/resources/canvas-tests.js"] if kind == "canvas" else ""
        frames[name] = frame(data["offline"], harness, source, helper)
        expected[name] = entry["tests"]
    for name, count in [("globals.js", 5), ("image-data.js", 3), ("canvas-batch.js", 4), ("interaction.js", 11)]:
        frames[name] = frame(data["offline"], harness, (HERE / name).read_text(encoding="utf8"))
        expected[name] = count
    caps = json.loads(run([cli, "capabilities", "--json"])[0])
    names = caps["scriptHost"]["webGlobals"]
    check = "test(()=>{for(const k of " + json.dumps(names) +         ")assert_not_equals(globalThis[k],undefined,k)},'declared globals')"
    frames["surface"] = frame(data["offline"], harness, check)
    expected["surface"] = 1
    frames["timeout"] = frame(data["offline"], harness, "async_test('never finishes')")
    report = dict(revision=LOCK["revision"], host=data["hostCache"], setupSeconds=setup,
                  groups=groups, engine=args.engine, rounds=args.rounds,
                  skipped=[e["path"] for e in files if e["mode"] in totals and e["mode"] not in groups],
                  blocked=blocked, results={}, runs=[])
    results = report["results"]

    def record(key, value):
        raw = value["steps"][-1]["semantics"]["value"]
        result = {"error": "completion pending"} if raw == "pending" else json.loads(raw)
        require(results.setdefault(key, result) == result, ("unstable", key))

    def measure(keys, label):
        trace = io.BytesIO()
        stats = batch(data["executable"], frames, None, keys, trace, label, validate=record)
        rows = [json.loads(line) for line in trace.getvalue().splitlines()]
        report["runs"].append(dict(label=label, seconds=stats["seconds"], pid=stats["pid"],
                                   cases=[[r["case"], r["seconds"]] for r in rows]))
        if not label.startswith("single-"):
            print(label, len(keys), round(stats["seconds"] * 1000, 2), "ms")

    keys = list(frames)
    order = [k for i in range(args.rounds) for k in (keys if i % 2 == 0 else keys[::-1])]
    if args.fresh:
        for key in order:
            measure([key], "single-" + key)
    measure(order, "paired-batch")
    require(set(results)==set(keys), "Incomplete batch")
    inventory = json.loads(run([cli, "api", "--json"])[0])["contracts"]
    failures = assess(report, files, inventory, json.loads((HERE/"differences.json").read_bytes()))
    for difference in report["knownDifferences"]:
        print("Tracked discrepancy", difference["path"], len(difference["failures"]), difference["reason"])
    for key, count in expected.items():
        if key in inputs:
            continue  # upstream status, identity, count and exact differences checked by assess
        result = results[key]
        tests = result.get("tests", [])
        if result.get("status") != 0 or len(tests) != count or any(t[0] != 0 for t in tests):
            failures.append(key)
            print(key, str(result)[:400])
    timeout = results["timeout"]
    if (timeout.get("status") != 2 or len(timeout.get("tests", [])) != 1
            or timeout["tests"][0][1] != "never finishes"):
        failures.append("timeout")
        print("timeout", timeout)
    for mode in groups:
        group = [e["path"] for e in LOCK["files"] if e["mode"] == mode]
        tests = [t for k in group for t in results[k].get("tests", [])]
        print(mode, "subtests passed / total", sum(t[0] == 0 for t in tests), len(tests))
    report["failures"] = failures
    suffix = "-" + "-".join(groups) if args.group else ""
    (OUT / f"report-{args.engine}{suffix}.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    summary = report["coverage"]
    line = (f"WPT {args.engine} ({', '.join(groups)}): {summary['upstreamPassed']}/{summary['upstreamTotal']} "
            f"upstream passed, {summary['localPassed']} local passed, "
            f"{sum(len(d['failures']) for d in report['knownDifferences'])} known differences, "
            f"{len(blocked)} blocked, {summary['mapped']}/{summary['contracts']} contracts linked to cases")
    print(line)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"],"a",encoding="utf8") as output:
            print(line + "\n", file=output)
    require(not failures, failures)


if __name__ == "__main__":
    os.chdir(ROOT)
    main()
