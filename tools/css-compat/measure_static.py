"""Measure rotating Rust fixtures without substituting for the complete CSS gate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
from statistics import median
import tempfile

from gate_metrics import ROOT, counts, run_gate, rust_trace
from native_hosts import NativeHosts, expected_host
import relations
from verify import digest, inventory, manifest

# Successful step counts per mode, in execution order. Each viewport mode also rejects width 0.
CASES = {"text_case": [1] * 7, "orientation": [1] * 4, "media-logic": [1] * 4,
         "viewport_axes": [1] * 4 + [12], "states": [19, 16, 7, 9]}
FRAMES = {"text_case": 7, "orientation": 4, "media-logic": 4, "viewport_axes": 10, "states": 3}


def relation_evidence(hosts, log):
    scenarios = manifest()["relations"]["scenarios"]
    cases = list(relations.fixtures())
    if [f[0] for f in cases] != list(scenarios) or len(hosts) != 2 * len(cases):
        raise ValueError("Missing or reordered relations fixtures")
    checks = [f"Chrome {key} bounds passed" for key, spec in scenarios.items() if spec[2]]
    if [line for line in log.splitlines() if line.startswith("Chrome ")] != checks:
        raise ValueError("Changed relations Chrome coverage")
    static_entries = set()
    for i, (name, source, steps, theme, reference, _) in enumerate(cases):
        count, behavior, browser = scenarios[name]
        if count != len(steps) or browser != (reference is not None):
            raise ValueError(f"{name}: changed relations scenario")
        data = source.replace("\n", os.linesep).encode()
        sheet = hashlib.sha256(relations.modal_sheet()).hexdigest() if name == "modal" else None
        for index, mode in enumerate(("required", "off")):
            row = hosts[2 * i + index]
            engine, execution = expected_host(data, index, behavior)
            if (row["returncode"] or row["mode"] != mode or row["engine"] != engine
                    or row["execution"] != execution or row["steps"] != count
                    or row["source"] != hashlib.sha256(data).hexdigest()
                    or row["scenario"] != hashlib.sha256(json.dumps(steps, sort_keys=True).encode()).hexdigest()
                    or row.get("stylesheet") != sheet
                    or row.get("options", []) != (["--theme", theme] if theme else [])):
                raise ValueError(f"{name}: unexpected {mode} input or execution")
            if execution == "static-rust":
                if row["entry"] in static_entries:
                    raise ValueError(f"{name}: static entry reused")
                static_entries.add(row["entry"])


def evidence(label, hosts, rustc, warm, log=""):
    if warm and rustc["units"]:
        raise ValueError(f"{label}: unexpected warm compilation {rustc}")
    if label == "relations":
        relation_evidence(hosts, log)
        if warm and any(h["cache"]["cargoFresh"] is not True for h in hosts):
            raise ValueError("relations: unexpected Cargo rebuild")
        return stable_workload(hosts)
    workloads = []
    for mode, execution in (("required", "rust-view"), ("off", "static-rust")):
        rows = [h for h in hosts if h["mode"] == mode]
        ok = [h for h in rows if h["returncode"] == 0]
        if ([h.get("steps") for h in ok] != CASES[label] or
                sum(h["frames"] for h in ok) != FRAMES[label] or
                [bool(h["returncode"]) for h in rows] != [False] * len(ok) + [True] * int(label == "viewport_axes")):
            raise ValueError(f"{label}: missing or extra {mode} executions")
        if any(h["execution"] != execution or h["engine"] != "native" for h in ok):
            raise ValueError(f"{label}: unexpected execution path")
        workload = [(h["source"], h.get("stylesheet"), h["scenario"]) for h in rows]
        if len(set(workload)) != len(rows) or (label == "states" and any(not css for _, css, _ in workload)):
            raise ValueError(f"{label}: duplicate input or missing stylesheet")
        if label == "viewport_axes" and len({h["source"] for h in rows[-3:]}) != 1:
            raise ValueError("Viewport resize or rejection changed the initial tree")
        if mode == "off":
            slots = {(h["source"], h.get("stylesheet"), h["entry"]) for h in rows}
            if len(slots) != len({h["entry"] for h in rows}) or len(slots) != len({s[:2] for s in slots}):
                raise ValueError(f"{label}: static inputs and directories must correspond one-to-one")
        workloads.append(workload)
        if warm and any(h["cache"]["cargoFresh"] is not True for h in ok):
            raise ValueError(f"{label}: unexpected Cargo rebuild")
    if workloads[0] != workloads[1]:
        raise ValueError(f"{label}: different native inputs")
    if any(h["mode"] not in ("required", "off") for h in hosts):
        raise ValueError(f"{label}: unknown host")
    return stable_workload(hosts)


def stable_workload(hosts):
    return [{k: v for k, v in h.items() if k not in ("seconds", "cache")} for h in hosts]


def check_relation_edits(cli, folder, units):
    """Exercise real invalidation on one entry, outside the warm timing window."""
    folder.mkdir()
    cases = {name: (source, steps) for name, source, steps, *_ in relations.fixtures()}
    records = []
    # Same model with different template, different model, restore, unchanged.
    for index, name in enumerate(("checked", "filtered", "alternatives", "checked", "checked")):
        source, steps = cases[name]
        (folder / "App.rv").write_text(source, encoding="utf8")
        (folder / "steps.json").write_text(json.dumps(steps), encoding="utf8")
        hosts = NativeHosts()
        for mode in ("required", "off"):
            units.write_bytes(b"")
            run = hosts.run(cli, folder, mode)
            if run.returncode:
                raise RuntimeError((name, mode, (run.stdout + run.stderr)[:2000]))
            trace = counts(units)
            cache = json.loads(run.stdout)["hostCache"]
            rebuild = index in (0, 2, 3) or (index == 1 and mode == "off")
            fresh = not rebuild
            if (trace["appLinkRequests"] != int(rebuild) or cache["cargoFresh"] is not fresh
                    or (fresh and trace["units"])):
                raise ValueError((name, mode, trace, cache))
            records.append(dict(name=name, mode=mode, steps=len(steps), rustc=trace, cache=cache))
    return records


def main():
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True, type=Path)
    parser.add_argument("--relations", action="store_true", help="Measure only the relations group")
    parser.add_argument("--check-edits", action="store_true", help="Also verify same-entry relation edits")
    args = parser.parse_args()
    if args.check_edits and not args.relations:
        parser.error("--check-edits requires --relations")
    cli = args.cli.resolve(strict=True)
    browser = args.browser.resolve(strict=True)
    fingerprint = digest(cli)
    parent = ROOT / "target/css-static"
    parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=parent))
    print(out, flush=True)
    env, units = rust_trace(out)
    commands = {key: cmd for key, cmd, _ in inventory(cli, browser, out)}
    baseline = {}
    times = []
    for trial in range(4):
        folder = out / str(trial)
        folder.mkdir()
        elapsed = {}
        for label in (["relations"] if args.relations else CASES):
            row = run_gate(folder, label, commands[label], False, env, True)
            hosts = [json.loads(line) for line in (folder / (label + ".hosts.jsonl")).read_bytes().splitlines()]
            log = (folder / (label + ".log")).read_text(encoding="utf8", errors="replace")
            inputs = evidence(label, hosts, row["rustc"], trial > 0, log)
            if baseline.setdefault(label, inputs) != inputs:
                raise ValueError(f"{label}: changed workload")
            elapsed[label] = row["seconds"]
        times.append(sum(elapsed.values()))
        print(trial, times[-1], elapsed, flush=True)
    if args.check_edits:
        os.environ.update(RUSTC_WRAPPER=env["RUSTC_WRAPPER"], TRACE_FILE=env["TRACE_FILE"])
        records = check_relation_edits(cli, out / "edits", units)
        (out / "edits.json").write_text(json.dumps(records, indent=2), encoding="utf8")
    if digest(cli) != fingerprint:
        raise ValueError("CLI changed during measurement")
    summary = dict(cli=fingerprint, groups=list(baseline), prepare=times[0], warm=times[1:], median=median(times[1:]))
    (out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf8")
    print(summary)


if __name__ == "__main__":
    main()
