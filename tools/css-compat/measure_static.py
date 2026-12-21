"""Measure the five rotating Rust fixtures without substituting for the complete CSS gate."""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import tempfile

from gate_metrics import ROOT, run_gate, rust_trace
from verify import digest, inventory

# Successful step counts per mode, in execution order. Each viewport mode also rejects width 0.
CASES = {"text_case": [1] * 7, "orientation": [1] * 4, "media-logic": [1] * 4,
         "viewport_axes": [1] * 4 + [12], "states": [19, 16, 7, 9]}
FRAMES = {"text_case": 7, "orientation": 4, "media-logic": 4, "viewport_axes": 10, "states": 3}


def evidence(label, hosts, rustc, warm):
    if warm and rustc["units"]:
        raise ValueError(f"{label}: unexpected warm compilation {rustc}")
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
    return [{k: v for k, v in h.items() if k not in ("seconds", "cache")} for h in hosts]


def main():
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True, type=Path)
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    browser = args.browser.resolve(strict=True)
    fingerprint = digest(cli)
    parent = ROOT / "target/css-static"
    parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=parent))
    print(out, flush=True)
    env, _ = rust_trace(out)
    commands = {key: cmd for key, cmd, _ in inventory(cli, browser, out)}
    baseline = {}
    times = []
    for trial in range(4):
        folder = out / str(trial)
        folder.mkdir()
        elapsed = {}
        for label in CASES:
            row = run_gate(folder, label, commands[label], False, env, True)
            hosts = [json.loads(line) for line in (folder / (label + ".hosts.jsonl")).read_bytes().splitlines()]
            inputs = evidence(label, hosts, row["rustc"], trial > 0)
            if baseline.setdefault(label, inputs) != inputs:
                raise ValueError(f"{label}: changed workload")
            elapsed[label] = row["seconds"]
        times.append(sum(elapsed.values()))
        print(trial, times[-1], elapsed, flush=True)
    if digest(cli) != fingerprint:
        raise ValueError("CLI changed during measurement")
    summary = dict(cli=fingerprint, prepare=times[0], warm=times[1:], median=median(times[1:]))
    (out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf8")
    print(summary)


if __name__ == "__main__":
    main()
