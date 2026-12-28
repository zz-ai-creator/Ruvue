"""Check real native snapshots against target_browser.py after the event matrix."""

import argparse
import json
from pathlib import Path

from matrix import NATIVE_SCENARIOS, OUT, hosts, verify_steps


def verify(folder, case, expected, check_focus):
    scenario = Path(__file__).with_name(NATIVE_SCENARIOS[case])
    actions = [next(iter(step)) for step in json.loads(scenario.read_bytes())]
    checked = []
    for entry, engine, mode, _ in hosts(case):
        path = folder / f"{case}-{entry}-{engine}-{mode}.json"
        data = json.loads(path.read_bytes())
        assert data["ok"] and data["engine"] == engine and data["execution"] == mode, path
        assert not data["requiresVm"], path
        verify_steps(data, actions, path)
        frames = [s["elements"] for s in data["steps"] if s["action"] == "tree"]
        assert len(frames) == len(expected), path
        for nodes, (order, selected) in zip(frames, expected):
            logs = [n["text"] for n in nodes if (n["text"] or "").startswith("Log ")]
            assert logs == [f"Log {order}."], (path, logs, order)
            values = [n["checked"] for n in nodes if n["role"] == "Checkbox"]
            assert type(selected) is bool and len(values) == 1 and values[0] is selected, (path, values, selected)
            if check_focus:
                assert [n["label"] for n in nodes if n["focused"]] == ["Run"], path
        checked.append(mode)
    assert checked == ["rust-view", "static-rust"], checked
    return len(checked) * len(expected)


def main():
    if not __debug__:
        raise RuntimeError("Enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", default="1", choices=("1", "1.25", "2"))
    args = parser.parse_args()
    folder = OUT / f"scale-{args.scale}"
    ref = json.loads((OUT / "target-browser.json").read_bytes())
    frames = 0
    for name, cases in (
        ("direct", ("DirectClick", "LookupClick", "HelperClick", "TaskHelper", "HandleClick")),
        ("current", ("CurrentClick",)),
        ("branch", ("BranchClick", "MatchClick")),
        ("loop", ("LoopClick",)),
    ):
        order, state, focused = ref[name]
        assert focused is True
        if name != "loop":
            assert state == [True, 2]
            # Both browser handlers append Y only for a checked, determinate box.
            assert order.endswith("Y")
            state = True
        for case in cases:
            frames += verify(folder, case, [(order, state)], True)
    for case in ("EmitClick", "EmitClickProps", "ContextClick"):
        frames += verify(folder, case, ref["emitted"], False)
    print(ref["browser"], frames, "native snapshots matched")


if __name__ == "__main__":
    main()
