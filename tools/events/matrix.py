"""Replay event scenarios and check the actual runtime, engine, and every action."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
OUT = ROOT / "target/event-matrix"


KEY_ROUTE = ("Hint", "Overlay", "Submenu")


def hosts(case):
    if case in KEY_ROUTE:
        for engine in ("quickjs", "v8"):
            for mode in ("shared", "compiled"):
                yield case, engine, mode, ["--engine", engine]
        return
    rust = case + ("rust" if case == "Edit" else "")
    if case not in ("LocalTargets","Authored","NamedOn","Dispatch","PlatformListener","MixedOrder","DynamicDispatch","TemplateDispatch","DispatchRadio","DispatchChoice"):
        yield rust, "native", "rust-view", []
        yield rust, "native", "static-rust", ["--release"]
    if case in ("ConditionalRelay","RelayModifiers","MaxHeight","Crumb","GroupHeading","OptionalForward","CollectionHost","PaintOrder","OptionalLink","SlotForward","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent"):
        return
    if case=="Snapshot":
        case="Common"
    for lang in ("TS", "JS"):
        entry = case + (lang.lower() if case == "Edit" else lang)
        if not (HERE / f"{entry}.rv").is_file():
            if case == "Keys":
                continue
            raise FileNotFoundError(entry)
        for engine in ("quickjs", "v8"):
            for mode in ("shared", "compiled"):
                yield entry, engine, mode, ["--engine", engine]


def reject_forged_input(cmd, env, out, engine):
    with tempfile.TemporaryDirectory(dir=out) as name:
        root = Path(name)
        parent = root / "ControlledParentTS.rv"
        parent.write_bytes((HERE / parent.name).read_bytes())
        child = root / "ControlledFieldTS.rv"
        original = (HERE / child.name).read_text(encoding="utf-8")
        forged = original.replace('emit("change",e,', 'emit("change",{type:"input"},')
        if original == forged:
            raise RuntimeError("Missing forwarding site in ControlledFieldTS")
        child.write_text(forged, encoding="utf-8")
        result = subprocess.run([*cmd[:2], parent, *cmd[3:]], cwd=ROOT, env=env, capture_output=True)
        data = json.loads(result.stdout)
        if not result.returncode or data["ok"] or not any(
            "Expected an active InputEvent" in diagnostic["message"]
            for diagnostic in data["diagnostics"]
        ):
            raise RuntimeError(f"Unexpected forged event result for {engine}: {data}")
        print("Rejected forged input in", engine, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("ruvis", type=Path)
    parser.add_argument("--case", action="append", choices=("ClientRect","TabDelegation","ConditionalRelay","RelayModifiers","DispatchRadio","DispatchChoice","InlineChoice","InlineClick","Direction","MaxHeight","Crumb","Busy","LocalTargets","Inert","GroupHeading","OptionalForward","CollectionHost","MenuAttributes","MenuRole","RedirectFocus","DetachedFocus","ModalFocus","MenuDelegate","PaintOrder","SwitchInput","BoundRadio","BoundCheck","PlatformListener","MixedOrder","DynamicDispatch","TemplateDispatch","Dispatch","CancelEdit","CancelMove","RangeInput","OptionalLink","SlotForward","BoundSelect","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent","LineBreak","LiveStores","LiveDrag","TypedRelay","ControlledParent","LiveControl","Popover","Movement","DragPoint","DragMods","ContactCapture","Contact","PointerMods","Wheel","ChoiceValue","BeforeValue","EditorParent","ControlledOnce","Controlled","InputVeto","ReactiveCapture","ModelInput","Implicit","SnapshotChoice","Snapshot","Guard","Middle","Related","Composed","Path","Controls","Common","DynamicOn","NamedOn","ObjectOn","ComponentOnce","ComponentEmit","TransitionPseudo","AnimationPseudo","AnimationReduce","AnimationDetach","AnimationHide","AnimationRemove","Transition","AnimationCancel","AnimationSkip","AnimationJump","Scroll", "IntersectScroll", "Intersect", "Observe", "Resize", "Resource", "AutoDrag", "Data", "Capture", "Transfer", "Aria", "Propagation", "Choice", "Commit", "Lazy", "AnchorToggle", "Dialog", "FormData", "FormOwner", "Form", "Reset", "Authored", "SelectParent", "SelectCapture", "SelectEvent", "SelectValidity", "ResetSelect", "ResetChoice", "CheckedDefault", "Radio", "Prevent", "Toggle", "Activation", "SingleArrows", "SelectionDrag", "Selection", "Clipboard", *KEY_ROUTE, "Boundary", "Pointer", "Edit", "Keys", "Animation"))
    parser.add_argument("--scale", default="1", choices=("1", "1.25", "2"))
    args = parser.parse_args()
    out = OUT / f"scale-{args.scale}"
    out.mkdir(parents=True, exist_ok=True)
    for case in args.case or ["Selection", "Hint", "Boundary", "Pointer", "Edit", "Keys", "Animation"]:
        folder = ROOT / "crates/ruvue-backend-ruvis/tests/fixtures/key-route" if case in KEY_ROUTE else HERE
        scenario = folder / ("resource.json" if case=="ResourceParent" else "data.json" if case=="LiveDrag" else "modelinput.json" if case=="ReactiveCapture" else "common.json" if case=="Snapshot" else "controls.json" if case=="Guard" else "animationcancel.json" if case=="AnimationRemove" else f"{case.lower()}.json")
        actions = [next(iter(step)) for step in json.loads(scenario.read_text(encoding="utf8"))]
        fixture = {"InlineChoice":"Choice", "SelectionDrag":"Selection", "AnimationReduce":"AnimationJump", "AnimationCancel":"AnimationJump", "AnimationSkip":"AnimationJump"}.get(case,case)
        for entry, engine, mode, flags in hosts(fixture):
            env = os.environ.copy()
            env.pop("RUVUE_DEV_HOST", None)
            if engine != "native":
                env["RUVUE_DEV_HOST"] = "required" if mode == "shared" else "off"
            path = out / f"{case}-{entry}-{engine}-{mode}.json"
            cmd = [args.cli.resolve(), "test", folder / f"{entry}.rv", "--scenario",
                   scenario, "--scale", args.scale, *([] if str(args.ruvis) == "crates.io" else ["--ruvis-path", args.ruvis.resolve()]), "--json", *flags]
            if fixture == "AnimationJump":
                cmd.extend(["--motion", "no-preference"])
            with path.open("wb") as stream:
                subprocess.run(cmd, cwd=ROOT, env=env, stdout=stream, check=True)
            result = json.loads(path.read_bytes())
            actual = (result["engine"], result["execution"], result["requiresVm"])
            if actual != (engine, mode, engine != "native"):
                raise RuntimeError(f"Unexpected host in {path}: {actual}")
            if not result["ok"] or [s["action"] for s in result["steps"] if s["ok"]] != actions:
                raise RuntimeError(f"Failed or incomplete scenario in {path}")
            if case == "Direction":
                rows=[s for s in result["steps"] if s["action"]=="inspect"]
                assert [s["style"].get("background") for s in rows] == ["#112233","#445566","#112233"], rows
                assert [s["semantics"]["current"] for s in rows] == ["page",None,None], rows
            if case == "TabDelegation":
                group, *tabs = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                assert group["role"] == "TabList" and group["orientation"] == "horizontal", group
                assert [(t["role"], t["name"], t["selected"], t["disabled"]) for t in tabs] == [
                    ("Tab", "One", True, False), ("Tab", "Two", False, False), ("Tab", "Three", None, True)
                ] * 2, tabs
            if case == "Crumb":
                records = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                assert [r["role"] for r in records] == ["Navigation","List","ListItem"] + ["Button"]*6, records
                colors = [s["style"].get("background") for s in result["steps"] if s["action"] == "inspect"]
                assert colors[3:] == ["#112233"]*3 + ["#445566","#112233","#778899"], colors
                assert [(r["current"],r["disabled"]) for r in records[3:6]] == [
                    ("page", True), (None, False), ("page", True)
                ], records
            if case == "MaxHeight":
                y = [step["layoutBounds"]["y"] for step in result["steps"] if step["action"] == "inspect"]
                assert [value - y[0] for value in y] == [0,0,40,80,40,0,80,0], y
            if case == "Busy":
                records = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                for record, expected in zip(records, [True,False,None,False,True,False], strict=True):
                    assert record["role"] == "ProgressBar" and record.get("busy") is expected, record
                    assert not record["focused"] and record.get("valueNow") is None, record
            if case == "MenuRole":
                states = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                actual_roles = [(item["role"], item.get("checked")) for item in states]
                if actual_roles != [("MenuItem", None), ("MenuItemCheckbox", False),
                                    ("MenuItemRadio", True), ("MenuItem", None)]:
                    raise RuntimeError(f"Incorrect role or checked state in {path}: {actual_roles}")
            if case == "OptionalRange":
                records = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                values = ("valueMin", "valueNow", "valueMax")
                for record, expected in zip(records, [None, 0, None, 0, 0.5, None], strict=True):
                    if expected is None:
                        assert not any(key in record for key in values), record
                    else:
                        assert [record[key] for key in values] == [0, expected, 1], record
            print(path.name, len(actions), flush=True)
            if entry == "ControlledParentTS" and mode == "shared":
                reject_forged_input(cmd, env, out, engine)


if __name__ == "__main__":
    main()
