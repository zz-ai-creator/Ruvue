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


KEY_ROUTE = ("Modal", "Hint", "Overlay", "Submenu")


def hosts(case):
    if case in KEY_ROUTE:
        for engine in ("quickjs", "v8"):
            for mode in ("shared", "compiled"):
                yield case, engine, mode, ["--engine", engine]
        return
    rust = case + ("rust" if case == "Edit" else "")
    if case not in ("SearchScript","LocalTargets","Authored","NamedOn","Dispatch","ListenerErrors","EventBus","PassiveDefaults","RemountPath","ChildChoice","FormMutate","ComponentPath","GlobalPhase","PlatformListener","MixedOrder","DynamicDispatch","TemplateDispatch","ScriptForm","ElementClick","DispatchRadio","DispatchChoice"):
        yield rust, "native", "rust-view", []
        yield rust, "native", "static-rust", ["--release"]
    if case in ("EditableOwner","ActiveOption","ListRoles","RadioOrderRtl","RadioOrder","InitialTrap","TrapFocus","NoteAutofocus","NoteTab","NoteOffset","Note","FocusReference","SearchEnter","SearchClear","TagNames","DisabledScope","OptionalPressed","MediaBands","ScrollFocus","DialogRole","DialogOrigin","InlineDom","Announce","MotionFocus","DialogRestore","BackdropFocus","ScopedOrder","ScopedHost","ManualOverlay","DocumentCapture","ConditionalRelay","RelayModifiers","MaxHeight","Crumb","GroupHeading","OptionalForward","CollectionHost","PaintOrder","OptionalLink","SlotForward","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalSelect","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent"):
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
            # RawParent uses a script parent and a Rust child. It must
            # execute a native view with a VM for the parent.
            if case == "RawParent":
                yield entry, engine, "rust-view", ["--engine", engine]
                continue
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
    parser.add_argument("--case", action="append", choices=("DynamicDir","SearchScript","EditableOwner","ActiveOption","ListRoles","RadioOrderRtl","RadioOrder","InitialTrap","InitialTrapReverse","TrapFocus","NoteAutofocus","NoteTab","NoteOffset","Note","FocusReference","SearchEnter","SearchClear","TagNames","DisabledScope","OptionalPressed","Placeholder","ToolbarRadio","Toolbar","RawParent","DetachedPath","Reflow","InlineName","MotionReverse","MotionHeld","MotionBoth","MotionHover","ViewportMotion","MediaBands","ScrollFocus","ListenerErrors","EventBus","PassiveDefaults","RemountPath","ChildChoice","FormMutate","ComponentPath","DialogRole","DialogReverse","DialogOrigin","InlineDom","Announce","MotionFocus","DialogRestore","BackdropFocus","ScopedOrder","ScopedHost","ManualOverlay","DocumentCapture","ActivationForm","PathElement","ClientRect","TabDelegation","ConditionalRelay","RelayModifiers","ScriptForm","ElementClick","DispatchRadio","DispatchChoice","InlineChoice","InlineClick","Direction","MaxHeight","Crumb","Busy","LocalTargets","Inert","GroupHeading","OptionalForward","CollectionHost","MenuAttributes","MenuRole","RedirectFocus","DetachedFocus","ModalFocus","MenuDelegate","PaintOrder","SwitchInput","BoundRadio","BoundCheck","GlobalPhase","PlatformListener","MixedOrder","DynamicDispatch","TemplateDispatch","Dispatch","CancelEdit","CancelMove","RangeInput","OptionalLink","SlotForward","SelectSilent","SelectRebind","SelectBubble","SelectScope","SelectRoot","SelectRootPopup","BoundRendered","SelectRendered","SelectRewrite","SelectOrigin","BoundSelect","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalSelect","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent","LineBreak","LiveStores","LiveDrag","TypedRelay","ControlledParent","LiveControl","Popover","Movement","DragPoint","DragMods","ContactCapture","Contact","PointerMods","Wheel","ChoiceValue","BeforeValue","EditorParent","ControlledOnce","Controlled","InputVeto","ReactiveCapture","ModelInput","Implicit","SnapshotChoice","Snapshot","Guard","Middle","Related","Composed","Path","Controls","Common","DynamicOn","NamedOn","ObjectOn","ComponentOnce","ComponentEmit","TransitionPseudo","AnimationPseudo","AnimationReduce","AnimationDetach","AnimationHide","AnimationRemove","Transition","AnimationCancel","AnimationSkip","AnimationJump","Scroll", "IntersectScroll", "Intersect", "Observe", "Resize", "Resource", "AutoDrag", "Data", "Capture", "Transfer", "Aria", "Propagation", "Choice", "Commit", "Lazy", "AnchorToggle", "Dialog", "FormData", "FormOwner", "Form", "Reset", "Authored", "SelectParent", "SelectCapture", "SelectEvent", "SelectValidity", "ResetSelect", "ResetChoice", "CheckedDefault", "Radio", "Prevent", "Toggle", "Activation", "SingleArrows", "SelectionDrag", "Selection", "Clipboard", *KEY_ROUTE, "Boundary", "Pointer", "Edit", "Keys", "Animation"))
    parser.add_argument("--scale", default="1", choices=("1", "1.25", "2"))
    args = parser.parse_args()
    out = OUT / f"scale-{args.scale}"
    out.mkdir(parents=True, exist_ok=True)
    for case in args.case or ["Selection", "Hint", "Boundary", "Pointer", "Edit", "Keys", "Animation"]:
        folder = ROOT / "crates/ruvue-backend-ruvis/tests/fixtures/key-route" if case in KEY_ROUTE else HERE
        scenario = folder / ("resource.json" if case=="ResourceParent" else "data.json" if case=="LiveDrag" else "modelinput.json" if case=="ReactiveCapture" else "common.json" if case=="Snapshot" else "controls.json" if case=="Guard" else "animationcancel.json" if case=="AnimationRemove" else f"{case.lower()}.json")
        fill = {"MotionHeld": "forwards", "MotionBoth": "both"}.get(case)
        if fill:
            scenario = out / f"{case}.json"
            steps = json.loads((HERE / "motionhover.json").read_bytes())
            next(step for step in steps if "assertVisible" in step)["assertVisible"] = "Seen 0!"
            scenario.write_text(json.dumps(steps), encoding="utf8")
        actions = [next(iter(step)) for step in json.loads(scenario.read_text(encoding="utf8"))]
        fixture = {"InitialTrapReverse":"InitialTrap","MotionReverse":"MotionFocus","SelectRootPopup":"SelectRoot","DialogReverse":"DialogOrigin","InlineChoice":"Choice", "SelectionDrag":"Selection", "AnimationReduce":"AnimationJump", "AnimationCancel":"AnimationJump", "AnimationSkip":"AnimationJump"}.get(case,case)
        if fill:
            fixture = "MotionHover"
        for entry, engine, mode, flags in hosts(fixture):
            source = folder / f"{entry}.rv"
            if fill:
                css = source.read_text(encoding="utf8").replace("100ms linear;", f"100ms linear {fill};")
                source = out / f"{case}-{entry}.rv"
                source.write_text(css, encoding="utf8")
            env = os.environ.copy()
            env.pop("RUVUE_DEV_HOST", None)
            if engine != "native":
                env["RUVUE_DEV_HOST"] = "required" if mode == "shared" else "off"
            path = out / f"{case}-{entry}-{engine}-{mode}.json"
            cmd = [args.cli.resolve(), "test", source, "--scenario",
                   scenario, "--scale", args.scale, *([] if str(args.ruvis) == "crates.io" else ["--ruvis-path", args.ruvis.resolve()]), "--json", *flags]
            if fixture in ("DetachedPath", "AnimationJump", "MotionHover", "MotionFocus"):
                cmd.extend(["--motion", "no-preference"])
            with path.open("wb") as stream:
                subprocess.run(cmd, cwd=ROOT, env=env, stdout=stream, check=True)
            result = json.loads(path.read_bytes())
            actual = (result["engine"], result["execution"], result["requiresVm"])
            if actual != (engine, mode, engine != "native"):
                raise RuntimeError(f"Unexpected host in {path}: {actual}")
            if not result["ok"] or [s["action"] for s in result["steps"] if s["ok"]] != actions:
                raise RuntimeError(f"Failed or incomplete scenario in {path}")
            if case == "EditableOwner":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                owners = [n for frame in frames for n in frame if n["role"] == "EditableComboBox"]
                assert len(owners) == len(frames) == 8
                assert all(n["ariaAutoComplete"] == "list" for n in owners)
                assert [n["expanded"] for n in owners] == [False, False, True] + [False]*5
                assert [n["activeDescendant"] for n in owners] == [None, None, "blue"] + [None]*5
                assert [n["focused"] for n in owners] == [False] + [True]*7
                assert [n["value"] for n in owners] == ["", "a", "a", "Blue", "Blue", "b", "b", "b你"]
                selection = [n["selection"] for n in owners]
                assert [s["caret"] for s in selection[:6]] == [0, 1, 1, 4, 4, 1]
                assert selection[4]["text"] == "Blue"
                assert selection[6]["composing"] and selection[6]["display"] == "bni"
                assert not selection[7]["composing"] and selection[7]["caret"] == 2
            if case == "ActiveOption":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                parents = [n for frame in frames for n in frame if n["role"] in ("ListBox", "Menu")]
                assert [n["activeDescendant"] for n in parents] == ["blue"] * 4
                assert [n["focused"] for n in parents] == [False, True, True, True]
                assert [n["role"] for n in parents] == ["ListBox", "ListBox", "Menu", "ListBox"]
                assert [n["label"] for frame in frames for n in frame if n["role"] == "Group"] == ["Palette"] * 4
            if case == "ListRoles":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                lists = [n for frame in frames for n in frame if n["role"] in ("List", "ListBox")]
                items = [n for frame in frames for n in frame if n["role"] in ("ListItem", "Option")]
                assert [n["role"] for n in lists] == ["List", "ListBox", "ListBox", "ListBox", "List"]
                assert [n["role"] for n in items] == ["ListItem", "Option", "Option", "Option", "ListItem"]
                assert [n["ariaMultiselectable"] for n in lists] == [None, None, False, True, None]
                assert [n["selected"] for n in items] == [None, None, False, True, None]
                assert [n["disabled"] for n in items] == [False, False, True, False, False]
                assert [n["label"] for n in items] == ["", "Blue", "Blue", "Blue", ""]
            if case in ("NoteTab", "NoteOffset"):
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                hints = [e for frame in frames for e in frame if e.get("role") == "Note" and e.get("label") == "Hint"]
                scale = float(args.scale)
                offsets = [39] if case == "NoteTab" else [37.5, 46]
                expected = [int(x * scale + 0.5) / scale for x in offsets]
                assert len(hints) == len(expected), hints
                for e, x in zip(hints, expected, strict=True):
                    assert abs(e["layoutBounds"]["x"] - x) < 1e-5, e
                    assert abs(e["bounds"]["x"] - x) < 1e-5, e
                assert all(e["bounds"]["y"] == 36 for e in hints), hints
            if case == "ScrollFocus":
                rows = [s for s in result["steps"] if s["action"] == "inspect"]
                assert [s["semantics"]["focused"] for s in rows] == [False, True], rows
                assert all(s["bounds"] is None and s["layoutBounds"]["y"] == 232 for s in rows), rows
            if case == "TrapFocus":
                elements = next(s["elements"] for s in result["steps"] if s["action"] == "tree")
                dialog = [e for e in elements if e["role"] == "Dialog"]
                assert len(dialog) == 1 and dialog[0]["label"] == "Overflow"
                assert dialog[0]["ariaModal"] and dialog[0]["focused"]
                assert [e["role"] for e in elements if e["role"] in ("List", "ListItem")] == ["List", "ListItem", "ListItem"]
            if case == "DynamicDir":
                widths = [s["layoutBounds"]["width"] for s in result["steps"] if s["action"] == "inspect"]
                assert widths == [120, 80, 120, 120], widths
            if case == "Direction":
                rows=[s for s in result["steps"] if s["action"]=="inspect"]
                assert [s["style"].get("background") for s in rows] == ["#112233","#445566","#112233"], rows
                assert [s["semantics"]["current"] for s in rows] == ["page",None,None], rows
            if case in ("TagNames", "DisabledScope", "OptionalPressed"):
                states = [s["semantics"] for s in result["steps"] if s["action"] == "inspect"]
                if case == "OptionalPressed":
                    assert [s["ariaPressed"] for s in states] == [
                        None, None, False, False, True, True, None, None
                    ], states
                elif case == "DisabledScope":
                    assert [s["disabled"] for s in states] == [True, True, False, True, False], states
                else:
                    assert [s["disabled"] for s in states] == [False, False, True, True, True, False], states
                    assert states[1]["labelledBy"] == states[4]["labelledBy"] == "ada remove", states
            if case == "ToolbarRadio":
                radios = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                assert [(r["role"], r["name"], r["checked"]) for r in radios] == [
                    ("Radio", "Tags", False), ("Radio", "Tags", True),
                    ("Radio", "Tags", False), ("Radio", "End", False),
                ], radios
            if case == "Toolbar":
                bars = [step["semantics"] for step in result["steps"] if step["action"] == "inspect"]
                assert [(b["role"], b["name"], b["orientation"], b["focused"]) for b in bars] == [
                    ("Toolbar", "Edit", "horizontal", False),
                    ("Toolbar", "Options", "horizontal", False),
                    ("Toolbar", "Edit", "vertical", False),
                    ("Toolbar", "Edit", "horizontal", False),
                ], bars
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
            if case in ("InlineName", "InlineDom"):
                rows = [s["semantics"] for s in result["steps"] if s["action"] == "inspect"]
                expected = [("Group", "title", "Notice", "note", "Some more text."),
                            ("Group", "updated", "Ready", "note", "Some more text.")]
                if [(g["role"], g["labelledBy"], g["name"], g["describedBy"], g["description"]) for g in rows] != expected:
                    raise RuntimeError(f"Lost inline text association in {path}: {rows}")
            if case == "Announce":
                groups = [s["semantics"] for s in result["steps"] if s["action"] == "inspect"]
                if [(g["role"], g["name"], g["labelledBy"]) for g in groups] != [("Group", "Notice", "title")]:
                    raise RuntimeError(f"Incorrect live announcement group in {path}: {groups}")
            if fixture == "MotionHover":
                colors = [(s["label"], s["style"]["background"]) for s in result["steps"] if s["action"] == "inspect"]
                expected = [("Open", "#123456"), ("Moving", "#ffffff" if fill else "#123456"),
                            ("Moving", "#123456"), ("Static", "#123456")]
                if colors != expected:
                    raise RuntimeError(f"Unexpected hover sequence in {path}: {colors}")
            if case == "OptionalSelect":
                rows = [s["semantics"] for s in result["steps"] if s["action"] == "inspect"]
                if len(rows) != 1 or rows[0]["value"] is not None:
                    raise RuntimeError(f"Unmatched select value must deselect all options in {path}: {rows}")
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
