"""Exercise HTML disabling during activation in development and static Rust."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
# Expected focus before Tab, forward and backward destinations, event history.
# Down uses a physical press: the default focus action must see the disabled state.
CASES = {
    "Down": ([None, None], "After", "Before", "A"),
    "Edit": ([None], "After", "Before", "IO"),
    "Click": ([None], "After", "Before", "CB"),
    "Again": (["Again"], "Later", "Click", ""),
    "Later": ([None, None], "Restore", "Again", ""),
    "Restore": (["Before"], "After", None, "A"),
    "Middle": ([None], "Last", "First", ""),
}


def scenario(name, key):
    if name == "Down":
        point = [100, 95]
        steps = [{"click": "Before"}, {"pointerMove": point}, {"pointerDown": point},
                 {"tree": True}, {"pointerUp": point}]
    else:
        steps = [{"click": "Open"}] if name == "Middle" else []
        steps.append({"click": name})
        if name == "Edit":
            steps.append({"type": "6"})
        if name == "Later":
            steps.extend([{"tree": True}, {"advanceMs": 110}])
    return steps + [{"tree": True}, {"key": key}, {"tree": True}]


def verify(data, mode):
    assert data["ok"] and len(data["cases"]) == len(CASES) * 2
    expected = {name + key: (name, key) for name in CASES for key in ("Tab", "Shift+Tab")}
    for case in data["cases"]:
        name, key = expected.pop(case["id"])
        prefix, forward, backward, log = CASES[name]
        result = case["result"]
        assert result["ok"] and result["execution"] == mode and not result["requiresVm"]
        steps = result["steps"]
        assert len(steps) == len(scenario(name, key)) and all(s["ok"] for s in steps)
        frames = [s["elements"] for s in steps if s["action"] == "tree"]
        focus = [[e["label"] for e in frame if e.get("focused")] for frame in frames]
        target = prefix + [forward if key == "Tab" else backward]
        assert focus == [[] if label is None else [label] for label in target], (name, key, focus)
        for frame in frames[:-1]:
            labels = [e["text"] for e in frame if (e.get("text") or "").startswith("Log")]
            assert labels == [f"Log{log}!"], (name, key, labels)
    assert not expected


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("renderer", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        jobs = []
        for name in CASES:
            for key in ("Tab", "Shift+Tab"):
                path = folder / f"{name}{key}.json"
                path.write_text(json.dumps(scenario(name, key)), encoding="utf8")
                jobs.append(dict(id=path.stem, scale=1, theme="light", scenario=str(path)))
        matrix = folder / "matrix.json"
        matrix.write_text(json.dumps(jobs), encoding="utf8")
        for mode, flags in (("rust-view", []), ("static-rust", ["--release"])):
            cmd = [args.cli.resolve(), "test", HERE / "DisabledFocus.rv", "--ruvis-path",
                   args.renderer.resolve(), "--matrix", matrix, "--json", *flags]
            result = subprocess.run(cmd, stdout=subprocess.PIPE, check=True)
            verify(json.loads(result.stdout), mode)
            print(mode, len(jobs), "cases passed", flush=True)


if __name__ == "__main__":
    main()
