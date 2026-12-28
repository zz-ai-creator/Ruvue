"""Check spin DOM, editor and accessibility values in both native hosts."""
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SCENARIO = HERE / "spinbounds.json"
FIELDS = ("ariaValueNow", "valueNow", "accessibleValueNow", "accessibleValueText", "valueText")
EXPECTED = [
    ("9", 9, 5), ("-4", -4, 0), ("0.2", 0.2, 0.2), ("9", 9, 5), ("9", 9, 9),
    ("9", 9, 5), ("009", 9, 5), ("009", 9, 9), (None, None, None),
    (None, None, None), ("0.2", 0.2, 0.2),
]


def values(node):
    return tuple(node[field] for field in FIELDS)


def verify(report, mode):
    actions = [next(iter(step)) for step in json.loads(SCENARIO.read_bytes())]
    assert report["ok"] and report["execution"] == mode
    assert report["engine"] == "native" and not report["requiresVm"]
    steps = report["steps"]
    assert all(s["ok"] for s in steps) and [s["action"] for s in steps] == actions
    trees = [s["elements"] for s in steps if s["action"] == "tree"]
    inspections = iter(s for s in steps if s["action"] == "inspect")
    handles = set()
    for i, (frame, expected) in enumerate(zip(trees, EXPECTED, strict=True)):
        spins = [n for n in frame if n["role"] == "SpinButton"]
        assert len(spins) == 4
        by_name = {n["label"]: n for n in spins}
        handles.add(by_name["Count"]["id"])
        assert values(by_name["Count"]) == (*expected, "draft", "Pending"), (i, values(by_name["Count"]))
        assert values(by_name["Empty"]) == (None, None, None, "", None)
        assert values(by_name["Upper"]) == ("8", 8, 7, "fixed", None)
        assert values(by_name["Lower"]) == ("-4", -4, 3, "fixed", None)
        for label in ("Count", "Empty"):
            item = next(inspections)
            assert item["label"] == label
            assert values(item["semantics"]) == values(by_name[label])
            assert item["selection"]["display"] == by_name[label]["accessibleValueText"]
    assert len(handles) == 1 and next(inspections, None) is None
    print(mode, len(steps), "steps,", len(trees), "trees and", 2 * len(trees), "inspections passed")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions")
    cli, renderer = map(Path, sys.argv[1:])
    for mode, flags in (("rust-view", []), ("static-rust", ["--release"])):
        command = [cli.resolve(), "test", HERE / "SpinBounds.rv", "--scenario", SCENARIO,
                   "--ruvis-path", renderer.resolve(), "--json", *flags]
        verify(json.loads(subprocess.check_output(command)), mode)
