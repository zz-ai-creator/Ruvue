"""Run repository-owned scenarios through the already built desktop CLI."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
# Keep independent action counts so shortening a fixture cannot silently pass.
CASES = (
    ("remount", "tools/events/ComponentOnce.rv", "componentonce.json", 13, ("native",)),
    ("remount-ts", "tools/events/ComponentOnceTS.rv", "componentonce.json", 13, ("quickjs", "v8")),
    ("remount-js", "tools/events/ComponentOnceJS.rv", "componentonce.json", 13, ("quickjs", "v8")),
    ("record-cells", "tools/events/RecordCells.rv", "recordcells.json", 49, ("native",)),
    ("cancel-root", "tools/events/CancelRoot.rv", "cancelroot.json", 20, ("native",)),
    ("record-cells-ts", "tools/events/RecordCellsTS.rv", "recordcells.json", 49, ("quickjs", "v8")),
    ("cancel-root-ts", "tools/events/CancelRootTS.rv", "cancelroot.json", 20, ("quickjs", "v8")),
    ("record-cells-js", "tools/events/RecordCellsJS.rv", "recordcells.json", 49, ("quickjs", "v8")),
    ("cancel-root-js", "tools/events/CancelRootJS.rv", "cancelroot.json", 20, ("quickjs", "v8")),
    ("slot-order", "tools/events/ScopedOrder.rv", "scopedorder.json", 7, ("native",)),
    ("cancel-input", "tools/events/LiveParent.rv", "liveparent.json", 6, ("native",)),
    ("people", "examples/people/Rust.rv", "smoke.json", 5, ("native",)),
    ("people", "examples/people/People.rv", "smoke.json", 5, ("quickjs", "v8")),
    ("locale-switch", "examples/locale-switch/App.rv", "test.json", 11, ("native",)),
)


def check_report(report, engine, steps):
    expected_vm = engine != "native"
    if (report["ok"] is not True or report["engine"] != engine or not steps
            or report["requiresVm"] is not expected_vm
            or len(report["steps"]) != len(steps)
            or not all(s["ok"] is True for s in report["steps"])):
        raise ValueError(f"Incomplete scenario or incorrect engine: {engine}")


def run_case(cli, entry, scenario, engine):
    cmd = [cli, "test", entry, "--scenario", scenario, "--engine", engine, "--json"]
    result = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE)
    if result.returncode:
        raise RuntimeError(f"{entry}/{engine}: {result.stdout[-2400:].decode('utf8', 'replace')}")
    report = json.loads(result.stdout)
    check_report(report, engine, json.loads(scenario.read_bytes()))
    return report


def acceptance(cli):
    passed = []
    for name, source, fixture, count, engines in CASES:
        entry = ROOT / source
        scenario = entry.with_name(fixture)
        actions = [next(iter(step)) for step in json.loads(scenario.read_bytes())]
        if len(actions) != count:
            raise ValueError(f"Review scenario inventory: {fixture}")
        for engine in engines:
            key = f"application:{name}:{engine}"
            print("Running", key, flush=True)
            report = run_case(cli, entry, scenario, engine)
            if [s["action"] for s in report["steps"]] != actions:
                raise ValueError(f"Unexpected action sequence: {key}")
            passed.append(key)
    return passed
