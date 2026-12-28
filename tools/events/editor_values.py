"""Exercise script assignments and the native edit defaults with both Rust hosts."""
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
EXPECTED = {
    "EditorFocus": [
        [("Source", "x", 1), ("Destination", "Q😀", 2)],
        [("Source", "x", 1), ("Destination", "first", 0)],
        [("Source", "x", 1), ("Destination", "next", 4)],
        [("Source", "x", 1), ("Destination", "next", 4)],
    ],
    "EditorPlain": [[("Entry", "script", 6)], [("Entry", "scriptx", 7)]],
    "EditorLife": [[("Entry", "DOM", 3)], [("Entry", "fresh", 5)], [("Entry", "freshx", 6)]],
    "EditorWrite": [
        [("Field", "Q😀", 0), ("Memo", "old", 3)],
        [("Field", "ab", 2), ("Memo", "c\nd", 3)],
        [("Field", "final", 5), ("Memo", "c\nd", 3)],
        [("Field", "bound", 5), ("Memo", "c\nd", 3)],
        [("Field", "boundx", 6), ("Memo", "c\nd", 3)],
    ],
    "EditorRound": [[("Field", "nic", 3)], [("Field", "bc", 2)]],
}


def verify_shared(trees):
    split = ("AB", "A\nB")
    flat = ("AB", "AB")
    written = ("Local", "A\nB")
    updated = ("Next", "Next")
    expected = [split, written, written, updated] * 2
    for pair in [split, flat, split, split, split]:
        expected.extend([pair, ("Local", "Draft")])
    expected.extend([updated] * 3)
    for i, (frame, pair) in enumerate(zip(trees, expected, strict=True)):
        fields = {node["label"]: node["selection"]["display"]
                  for node in frame if node.get("selection")}
        assert (fields["Name"], fields["Memo"]) == pair, (i, fields, pair)
        assert fields["Signal"] == ("x" if i >= len(expected) - 2 else ""), (i, fields)


def verify_lazy(trees):
    split = ("AB", "A\nB")
    flat = ("AB", "AB")
    expected = [
        split, flat, ("Local", "AB"), split, ("Local", "A\nB"), flat,
        ("ABx", "AB"), ("ABx", "ABx"), ("Next", "Next"),
        ("ABx", "A\nB"), ("ABx", "ABx"), ("Localx", "A\nB"), ("Localx", "Localx"),
    ]
    for i, (frame, pair) in enumerate(zip(trees, expected, strict=True)):
        fields = {n["label"]: n["selection"]["display"] for n in frame if n.get("selection")}
        assert (fields["Name"], fields["Memo"]) == pair, (i, fields, pair)
        assert fields["Password"] == "•" * (12 if i < 3 else 14), i


def verify(report, mode, case):
    assert report["ok"] and report["execution"] == mode
    assert report["engine"] == "native" and not report["requiresVm"]
    scenario = json.loads((HERE / (case.lower() + ".json")).read_bytes())
    steps = report["steps"]
    assert all(s["ok"] for s in steps)
    assert [s["action"] for s in steps] == [next(iter(s)) for s in scenario]
    assert "private" not in json.dumps(report)
    trees = [s["elements"] for s in steps if s["action"] == "tree"]
    if case in ("EditorShared", "EditorLazy"):
        if case == "EditorShared":
            verify_shared(trees)
        else:
            assert all(word not in json.dumps(report) for word in ("Token", "Updated"))
            verify_lazy(trees)
        print(mode, case, len(steps), "steps passed", flush=True)
        return
    for frame, expected in zip(trees, EXPECTED[case], strict=True):
        fields = [(node["label"], node["selection"]) for node in frame
                  if node.get("selection") and node["label"] != "Password"]
        assert all(not sel["composing"] and not sel["text"] for _, sel in fields)
        actual = [(label, sel["display"], sel["caret"]) for label, sel in fields]
        assert actual == expected, (case, actual, expected)
    print(mode, case, len(steps), "steps passed", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions")
    cli, renderer = map(Path, sys.argv[1:])
    for host, flags in (("rust-view", []), ("static-rust", ["--release"])):
        for fixture in (*EXPECTED, "EditorShared", "EditorLazy"):
            command = [cli.resolve(), "test", HERE / (fixture + ".rv"), "--scenario",
                       HERE / (fixture.lower() + ".json"), "--ruvis-path", renderer.resolve(),
                       "--json", *flags]
            verify(json.loads(subprocess.check_output(command)), host, fixture)
