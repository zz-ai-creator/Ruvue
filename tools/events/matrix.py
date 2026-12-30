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


ADAPTER_CASES = {
    "AdapterGrid": "adaptergrid.json",
    "AdapterActive": "adapteractive.json",
    "AdapterKeyListeners": "keylisteners.json",
    "AdapterOrder": "adapterorder.json",
    "AdapterBridge": "adapterbridge.json",
    "AdapterMixed": "adaptermixed.json",
    "AdapterEvent": "adapterevent.json",
    "AdapterDelegate": "choicevalue.json",
    "AdapterChoice": "choice.json",
    "AdapterChoiceValue": "choicevalue.json",
    "AdapterSearchScript": "searchscript.json",
}


NATIVE_SCENARIOS = {
    "TimeoutAction": "timeoutaction.json",
    "OverlayChoice": "overlaychoice.json",
    "EmptyClip": "emptyclip.json",
    "ValueProperty": "valueproperty.json",
    "ListenerCapture": "listenercapture.json",
    "DocumentWheel": "documentwheel.json",
    "WebFormData": "webformdata.json",
    "WebFormClick": "activationform.json",
    "Teleport": "teleport.json",
    "TeleportEdit": "teleportedit.json",
    "LiveSnapshot": "livesnapshot.json",
    "CustomPort": "customport.json",
    "ResumeDispatch": "resumedispatch.json",
    "NestedDispatch": "nesteddispatch.json",
    "SyncRemount": "syncremount.json",
    "SyncImplicit": "syncimplicit.json",
    "SyncGuard": "syncimplicit.json",
    "SyncHelper": "syncimplicit.json",
    "NestedTree": "nestedtree.json",
    "DualRange": "dualrange.json",
    "OptionalPosition": "optionalposition.json",
    "TreeClick": "treeclick.json",
    "LoopClick": "loopclick.json",
    "ContextClick": "emitclick.json",
    "EmitClickProps": "emitclick.json",
    "EmitClick": "emitclick.json",
    "MatchClick": "branchclick.json",
    "BranchClick": "branchclick.json",
    "DirectClick": "directclick.json",
    "CurrentClick": "directclick.json",
    "LookupClick": "directclick.json",
    "PreeditModel": "preeditmodel.json",
    "CompositionTransfer": "compositiontransfer.json",
    "ActiveClick": "treeclick.json",
    "FocusOrder": "focusorder.json",
    "TagKeyClick": "tagkeyclick.json",
    "TargetClick": "treeclick.json",
    "TaskHelper": "directclick.json",
    "HelperClick": "directclick.json",
    "HandleClick": "directclick.json",
    "ClickOrder": "clickorder.json",
    "TreeStates": "treestates.json",
    "AnonymousRadio": "anonymousradio.json",
    "FlatRead": "flatread.json",
    "SelectorTree": "selectortree.json",

    "RebindDialog": "rebinddialog.json",
    "RebindOnce": "rebindonce.json",
    "FocusCommit": "focuscommit.json",
    "ListFocusdiv": "ListFocus.json",
    "ListFocusli": "ListFocus.json",
    "AnnouncementQueue": "AnnouncementQueue.json",
    "BoundDuration": "BoundDuration.json",
    "FrameAttributes": "FrameAttributes.json",
}


def hosts(case):
    if case == "Keyboard":
        yield case, "native", "rust-view", []
        yield case, "native", "static-rust", ["--release"]
        for lang in ("ts", "js"):
            for engine in ("quickjs", "v8"):
                for mode in ("shared", "compiled"):
                    yield f"{case}-{lang}", engine, mode, ["--engine", engine]
        return
    if case in KEY_ROUTE:
        for engine in ("quickjs", "v8"):
            for mode in ("shared", "compiled"):
                yield case, engine, mode, ["--engine", engine]
        return
    rust = case + ("rust" if case == "Edit" else "")
    if case not in (*ADAPTER_CASES,"SearchScript","LocalTargets","Authored","NamedOn","Dispatch","ListenerErrors","EventBus","Wrapper","PassiveDefaults","RemountPath","ChildChoice","FormMutate","ComponentPath","GlobalPhase","KeyListeners","PlatformListener","MixedOrder","CustomOrder","Rebind","RebindDynamic","DynamicDispatch","TemplateDispatch","KeyNames","ScriptForm","ElementClick","DispatchRadio","DispatchChoice"):
        yield rust, "native", "rust-view", []
        yield rust, "native", "static-rust", ["--release"]
    if case in NATIVE_SCENARIOS or case in ("BareScope","Subtree","ChildList","Carousel","OwnedOption","CommonClick","Separator","HiddenGrid","GridSelection","DataGrid","PointerOrigin","MenuAnchor","ButtonGrid","GridMode","EditableOwner","ActiveOption","ListRoles","RadioOrderRtl","RadioOrder","InitialTrap","TrapFocus","NoteAutofocus","NoteTab","NoteOffset","Note","FocusReference","SearchEnter","SearchClear","TagNames","DisabledScope","OptionalPressed","MediaBands","ScrollFocus","DialogRole","DialogOrigin","InlineDom","Announce","MotionFocus","DialogRestore","DialogEnd","BackdropFocus","ScopedOrder","ScopedHost","ManualOverlay","DocumentCapture","ConditionalRelay","RelayModifiers","MaxHeight","Crumb","GroupHeading","OptionalForward","CollectionHost","PaintOrder","OptionalLink","SlotForward","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalSelect","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent"):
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
            # Mixed cases use a script parent and a Rust child. They must
            # execute a native view with a VM for the parent.
            if case in ADAPTER_CASES or case == "RawParent":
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


def verify_listener_trace(result, steps, path):
    """Check the actual target and log even at steps without assertVisible."""
    initial = None
    inserted = False
    expected_log = "Log"
    for index, (action, row) in enumerate(zip(steps, result["steps"], strict=True)):
        if action.get("click") == "Insert":
            inserted = not inserted
        if "tree" not in action:
            continue
        if index + 1 < len(steps):
            expected_log = steps[index + 1].get("assertVisible", expected_log)
        nodes = row["elements"]
        ids = [n["id"] for n in nodes if n.get("elementId") == "target"]
        logs = [n["label"] for n in nodes if (n.get("label") or "").startswith("Log")]
        before = any(n.get("label") == "Before" for n in nodes)
        if initial is None:
            initial = ids
        if len(ids) != 1 or ids != initial or logs != [expected_log] or before != inserted:
            raise RuntimeError(f"{path} step {index}: ids={ids}, logs={logs}, Before={before}")


def verify_steps(result, actions, path):
    """Require the complete ordered trace, including any unexpected failures."""
    steps = result["steps"]
    if result["ok"] is not True or len(steps) != len(actions):
        raise RuntimeError(f"Failed or incomplete scenario in {path}: {len(steps)}/{len(actions)} steps")
    for index, (step, action) in enumerate(zip(steps, actions)):
        if step.get("ok") is not True or step.get("action") != action:
            raise RuntimeError(f"{path} step {index}: expected successful {action}, "
                               f"got {step.get('action')} with ok={step.get('ok')}")


def verify_parity(first, result, path):
    """Compare observable traces, keeping build paths and engine metadata out."""
    if result["diagnostics"]:
        raise RuntimeError(f"Unexpected diagnostics in {path}")
    fields = ("steps", "events", "diagnostics")
    # Python considers True == 1. Preserve JSON value types on the wire.
    trace = {name: json.dumps(result[name], sort_keys=True, allow_nan=False) for name in fields}
    if first is None:
        return path, trace
    reference, expected = first
    for field in fields:
        if expected[field] != trace[field]:
            raise RuntimeError(f"{field} differ between {reference} and {path}")
    return first


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("ruvis", type=Path)
    parser.add_argument("--require-parity", action="store_true",
                        help="Compare steps, emitted events and diagnostics across each case's hosts")
    parser.add_argument("--case", action="append", choices=("TraceLogin","SyncDispatch","Keyboard","CompositionCancel",*NATIVE_SCENARIOS,"BareScope","Subtree","ChildList","Carousel","OwnedOption","CommonClick","Separator","CompositionKeys","DynamicDir",*ADAPTER_CASES,"SearchScript","HiddenGrid","GridSelection","DataGrid","PointerOrigin","MenuAnchor","ButtonGrid","GridMode","EditableOwner","ActiveOption","ListRoles","RadioOrderRtl","RadioOrder","InitialTrap","InitialTrapReverse","TrapFocus","NoteAutofocus","NoteTab","NoteOffset","Note","FocusReference","SearchEnter","SearchClear","TagNames","DisabledScope","OptionalPressed","Placeholder","ToolbarRadio","Toolbar","RawParent","DetachedPath","Reflow","ScrollArea","InlineName","MotionReverse","MotionHeld","MotionBoth","MotionHover","ViewportMotion","MediaBands","ScrollFocus","ListenerErrors","EventBus","Wrapper","PassiveDefaults","RemountPath","ChildChoice","FormMutate","ComponentPath","DialogRole","DialogReverse","DialogOrigin","InlineDom","Announce","MotionFocus","DialogRestore","DialogEnd","BackdropFocus","ScopedOrder","ScopedHost","ManualOverlay","DocumentCapture","ActivationForm","PathElement","ClientRect","TabDelegation","ConditionalRelay","RelayModifiers","ScriptForm","ElementClick","DispatchRadio","DispatchChoice","InlineChoice","InlineClick","Direction","MaxHeight","Crumb","Busy","LocalTargets","Inert","GroupHeading","OptionalForward","CollectionHost","MenuAttributes","MenuRole","RedirectFocus","DetachedFocus","ModalFocus","MenuDelegate","PaintOrder","SwitchInput","BoundRadio","BoundCheck","GlobalPhase","KeyListeners","PlatformListener","MixedOrder","CustomOrder","Rebind","RebindDynamic","DynamicDispatch","TemplateDispatch","KeyNames","Dispatch","CancelEdit","CancelMove","RangeInput","OptionalLink","SlotForward","SelectSilent","SelectRebind","SelectBubble","SelectScope","SelectRoot","SelectRootPopup","BoundRendered","SelectRendered","SelectRewrite","SelectOrigin","BoundSelect","TaskParent","DynamicLabel","OptionalInject","ResourceParent","OptionalSelect","OptionalRange","OptionalName","RepeatedSlot","FallthroughParent","ExplicitRelay","ToggleRelay","PressRelay","LiveParent","LineBreak","LiveStores","LiveDrag","TypedRelay","ControlledParent","LiveControl","Popover","Movement","DragPoint","DragMods","ContactCapture","Contact","PointerMods","Wheel","ChoiceValue","BeforeValue","EditorParent","ControlledOnce","Controlled","InputVeto","ReactiveCapture","ModelInput","Implicit","SnapshotChoice","Snapshot","Guard","Middle","Related","Composed","Path","Controls","Common","DynamicOn","NamedOn","ObjectOn","ComponentOnce","ComponentEmit","TransitionPseudo","AnimationPseudo","CancelDelay","AnimationReduce","AnimationDetach","AnimationHide","AnimationRemove","Transition","AnimationCancel","AnimationSkip","AnimationJump","Scroll", "IntersectScroll", "Intersect", "Observe", "Resize", "Resource", "AutoDrag", "Data", "Capture", "Transfer", "Aria", "Propagation", "Choice", "Commit", "Lazy", "AnchorToggle", "Dialog", "FormData", "FormOwner", "Form", "Reset", "Authored", "SelectParent", "SelectCapture", "SelectEvent", "SelectValidity", "ResetSelect", "ResetChoice", "CheckedDefault", "Radio", "Prevent", "Toggle", "Activation", "SingleArrows", "SelectionDrag", "Selection", "Clipboard", *KEY_ROUTE, "Touch","Fullscreen","Boundary", "Pointer", "Edit", "Keys", "Animation"))
    parser.add_argument("--scale", default="1", choices=("1", "1.25", "2"))
    args = parser.parse_args()
    out = OUT / f"scale-{args.scale}"
    out.mkdir(parents=True, exist_ok=True)
    for case in args.case or ["Selection", "Hint", "Boundary", "Pointer", "Edit", "Keys", "Animation"]:
        folder = ROOT / "crates/ruvue-backend-ruvis/tests/fixtures/key-route" if case in KEY_ROUTE else HERE
        if case == "Keyboard":
            folder = ROOT / "tools/m35"
        scenario = folder / ("DataGrid.json" if case=="DataGrid" else "resource.json" if case=="ResourceParent" else "data.json" if case=="LiveDrag" else "modelinput.json" if case=="ReactiveCapture" else "common.json" if case=="Snapshot" else "controls.json" if case=="Guard" else "animationcancel.json" if case=="AnimationRemove" else f"{case.lower()}.json")
        if case in NATIVE_SCENARIOS:
            scenario = HERE / NATIVE_SCENARIOS[case]
        if case in ADAPTER_CASES:
            scenario = HERE / ADAPTER_CASES[case]
        fill = {"MotionHeld": "forwards", "MotionBoth": "both"}.get(case)
        if fill:
            scenario = out / f"{case}.json"
            steps = json.loads((HERE / "motionhover.json").read_bytes())
            next(step for step in steps if "assertVisible" in step)["assertVisible"] = "Seen 0!"
            scenario.write_text(json.dumps(steps), encoding="utf8")
        steps = json.loads(scenario.read_bytes())
        if isinstance(steps, dict):
            if steps.get("version") != 1:
                raise ValueError(f"Unsupported scenario version in {scenario}")
            steps = steps["steps"]
        actions = [next(iter(step)) for step in steps]
        fixture = {"InitialTrapReverse":"InitialTrap","MotionReverse":"MotionFocus","SelectRootPopup":"SelectRoot","DialogReverse":"DialogOrigin","InlineChoice":"Choice", "SelectionDrag":"Selection", "AnimationReduce":"AnimationJump", "AnimationCancel":"AnimationJump", "AnimationSkip":"AnimationJump"}.get(case,case)
        if fill:
            fixture = "MotionHover"
        first = None
        for entry, engine, mode, flags in hosts(fixture):
            source = folder / f"{entry}.rv"
            if fill:
                css = source.read_text(encoding="utf8").replace("100ms linear;", f"100ms linear {fill};")
                source = out / f"{case}-{entry}.rv"
                source.write_text(css, encoding="utf8")
            env = os.environ.copy()
            env.pop("RUVUE_DEV_HOST", None)
            if case in ("Rebind","RebindDynamic","RebindOnce","RebindDialog"):
                # Rebuild physical siblings while the DOM target stays mounted.
                env["RUVUE_NATIVE_REORDER"] = "0"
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
            if case == "PreeditModel" and any(token in json.dumps(result, ensure_ascii=False) for token in ("MyToken", "保密甲")):
                raise RuntimeError(f"Unmasked password in {path}")
            if case in ADAPTER_CASES and result["behavior"] != "mixed":
                raise RuntimeError(f"Expected a script parent with native child in {path}")
            actual = (result["engine"], result["execution"], result["requiresVm"])
            if actual != (engine, mode, engine != "native"):
                raise RuntimeError(f"Unexpected host in {path}: {actual}")
            verify_steps(result, actions, path)
            if args.require_parity:
                first = verify_parity(first, result, path)
            if case == "TraceLogin" and "FixtureOnly9" in json.dumps(result):
                raise RuntimeError(f"Unmasked component model in {path}")
            if case == "ComponentOnce":
                names = ("select", "select", "click", "click", "click", "select")
                expected = [
                    dict(name=name, args=[42, True] if name == "select" else [7, False],
                         site=1, key="", sequence=i)
                    for i, name in enumerate(names, 1)
                ]
                if result["events"] != expected:
                    raise RuntimeError(f"Unexpected component emissions in {path}")
            if case == "ControlledParent":
                expected = []
                for value in ("A", "AB"):
                    data = {"edited": True, "value": value} if engine == "native" else value
                    expected.extend([
                        ("update:modelValue", [value]),
                        ("change", [{"type": "input"}, data]),
                    ])
                if [(r["name"], r["args"]) for r in result["events"]] != expected:
                    raise RuntimeError(f"Unexpected model and forwarded input sequence in {path}")
            if case in ("Rebind", "RebindDynamic", "CustomOrder"):
                verify_listener_trace(result, steps, path)
            if case == "RebindDialog":
                ids = [[node["id"] for node in step["elements"] if node.get("elementId") == "modal"]
                       for step in result["steps"] if step["action"] == "tree"]
                if len(ids) != 4 or len(ids[0]) != 1 or ids != [ids[0], ids[0], ids[0], []]:
                    raise RuntimeError(f"Unexpected dialog lifetime in {path}: {ids}")
            if case in ("RebindDynamic", "RebindOnce"):
                ids = [[node["id"] for node in step["elements"] if node.get("elementId") == "target"]
                       for step in result["steps"] if step["action"] == "tree"]
                if (len(ids) != 5 or any(len(row) != 1 for row in ids)
                        or any(row != ids[0] for row in ids[1:4])
                        or (ids[4] == ids[0]) != (case == "RebindDynamic")):
                    raise RuntimeError(f"Unexpected listener target lifetime in {path}: {ids}")
            if case == "LiveSnapshot":
                ready = lambda seq: {"sequence": seq, "text": "Ready", "assertive": False}
                last = {"sequence": 4, "text": "Last", "assertive": True}
                assert [x["announcement"] for x in result["steps"] if x["action"] == "announcement"] == [
                    None, ready(1), ready(1), ready(2), last, last
                ]
            if case == "Teleport":
                s = result["steps"]
                ts=[x["elements"] for x in s if "elements" in x]
                rows=[]
                for t in ts:
                 b=[n for n in t if n['role']=='Button']
                 x,=[n for n in b if n['elementId']=='traveler']
                 rows.append((x['id'],[n['label'] for n in b],[n['label'] for n in b if n['focused']],next(n['text'] for n in t if str(n['text']).startswith('Log'))))
                assert len({r[0] for r in rows})==1
                assert [r[1].index('Child') for r in rows]==[3,1,1,1,3,4,3]
                assert [r[2] for r in rows]==[[],[],['Child'],['Mid'],[],[],[]]
                assert [r[3] for r in rows]==['Log .','Log PD.','Log PD.','Log PD.','Log PDPS.','Log PDPSPD.','Log PDPSPDP.']

            if case == "TeleportEdit":
                trees = [step["elements"] for step in result["steps"] if step["action"] == "tree"]
                assert [[n['label'] for n in t if n['role']][2:-1] for t in trees]==[
                    ['Existing','Editor','Second','Alternate'],
                    ['Existing','Second','Alternate','Editor'],
                    ['Existing','Editor','Second','Alternate'],
                    ['Alternate'],
                    ['Existing','Editor','Second','Alternate']]
                for name in ['Editor','Second']:
                    assert len({n['id'] for t in trees for n in t if n['label']==name and n['role']})==1
                assert not any(n['focused'] for n in trees[1])
            if case in ("ListFocusdiv", "ListFocusli"):
                tree = result["steps"][0]["elements"]
                first, second, passive = [e for e in tree if e["role"] == "ListItem"]
                assert (first["label"], first["description"]) == ("Title", "Body text")
                assert (first["labelledBy"], first["describedBy"]) == ("title", "body")
                assert [second["label"], passive["label"]] == ["Hidden stop", "Passive"]
                assert not any(e["focused"] for e in tree)
            if case == "HiddenGrid":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                assert [[n["selected"] for n in frame if n["role"] in ("Row", "GridCell")]
                        for frame in frames] == [[], [False, False, None], [], [True, True, None]]
            if case in ("AdapterGrid", "GridSelection", "DataGrid"):
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                for frame in frames:
                    owner, = [n for n in frame if n["role"] == "Grid"]
                    assert not owner["focused"] and owner["ariaMultiselectable"] is None
                    rows = [n for n in frame if n["role"] == "Row"]
                    assert [n["rowIndex"] for n in rows] == list(range(len(rows)))
                    cells = [n for n in frame if n["role"] in ("GridCell", "ColumnHeader")]
                    assert [(n["rowIndex"], n["columnIndex"]) for n in cells] == [
                        (i, j) for i in range(len(rows)) for j in range(2)]
                    assert all(n["selected"] is None for n in cells[1:])
                if case != "DataGrid":
                    values = ([None, False, True, None, False] if case == "AdapterGrid"
                              else [None, False, False, True, False, None])
                    for role in ("GridCell", "Row"):
                        assert [next(n["selected"] for n in f if n["role"] == role)
                                for f in frames] == values
                else:
                    assert all(n["selected"] is None for f in frames for n in f if n["role"] in ("Row","GridCell","ColumnHeader"))
            if case in ("ButtonGrid", "GridMode"):
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                if case == "ButtonGrid":
                    expected = [("GridCell", v, None) for v in (False, True, False)]
                    name = "Blue"
                else:
                    expected = [("Radio", None, False), ("Radio", None, True),
                                ("GridCell", True, None), ("GridCell", False, None),
                                ("Radio", None, False)]
                    name = "Red"
                assert len(frames) == len(expected)
                for frame, state in zip(frames, expected):
                    item, = [v for v in frame if v["type"] == "button" and v["label"] == name]
                    assert (item["role"], item.get("selected"), item.get("checked")) == state
                    owner, = [v for v in frame if v["label"] == "Palette"]
                    assert not owner["focused"]
                    if state[0] == "Radio":
                        assert owner["role"] == "RadioGroup"
                        continue
                    assert owner["role"] == "Grid"
                    rows = ["Blue Gray", "Metals"] if case == "ButtonGrid" else ["Red Blue"]
                    assert [v["label"] for v in frame if v["role"] == "Row"] == rows
                    assert (owner["rowCount"], owner["columnCount"]) == (len(rows), 2)
                    cells = [v for v in frame if v["role"] == "GridCell"]
                    assert [(v["rowIndex"], v["columnIndex"]) for v in cells] == [
                        (r,c) for r,row in enumerate(rows) for c,_ in enumerate(row.split())
                    ]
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
            if case in ("ActiveOption", "AdapterActive"):
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                parents = [n for frame in frames for n in frame if n["role"] in ("ListBox", "Menu")]
                assert [n["activeDescendant"] for n in parents] == ["blue"] * 4
                assert [n["focused"] for n in parents] == [False, True, True, True]
                assert [n["role"] for n in parents] == ["ListBox", "ListBox", "Menu", "ListBox"]
                assert [n["label"] for frame in frames for n in frame if n["role"] == "Group"] == ["Palette"] * 4
                active = [(n["role"], n["selected"], n["checked"]) for frame in frames
                          for n in frame if n["label"] == "Blue" and n["role"]]
                option = ("Option", True, None)
                assert active == [option, option, ("MenuItemCheckbox", None, False), option]
            if case == "Carousel":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                assert [n["controlsList"] for f in frames for n in f if n["role"] == "Button"] == [
                    ["two", "one"], ["one", "two"], ["one"], []]
                assert [n["ariaRoleDescription"] for f in frames for n in f if n["role"] == "Region"] == [
                    "carousel", "carousel", "carousel", None]
                assert [sum(n["role"] == "TabPanel" for n in f) for f in frames] == [2, 2, 1, 2]
            if case == "OwnedOption":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                assert [n["ariaOwns"] for f in frames for n in f if n["role"] == "Generic"] == [None, "choices", None]
                assert [(n["role"], n["selected"], n["ariaPressed"]) for f in frames for n in f
                        if n["label"] == "Ben" and n["role"]] == [
                    ("Button", None, False), ("Option", False, None), ("Button", None, False)]
            if case == "Separator":
                rows = [n for step in result["steps"] if step["action"] == "tree"
                        for n in step["elements"] if n["role"] == "Separator"]
                assert [(n["label"], n["value"], n["orientation"], n["focused"]) for n in rows] == [
                    ("Resize column", None, "horizontal", True)]
            if case == "NestedTree":
                snapshots = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                assert len(snapshots) == 3
                for nodes, role in zip(snapshots, ("Tree", "Group", "Tree"), strict=True):
                    parent = "Shared Local" if role == "Tree" else "Shared"
                    assert [(n["role"], n["label"]) for n in nodes if n["role"] in ("Tree", "TreeItem", "Group")] == [
                        ("Tree", "Library"), ("TreeItem", parent), (role, "Local"),
                        ("TreeItem", "Private"), ("TreeItem", "Downloads"), ("TreeItem", "Recent")]
            if case == "DualRange":
                for step in result["steps"]:
                    if step["action"] == "tree":
                        sliders = {n["label"]:(n["orientation"],n["ariaOrientation"]) for n in step["elements"] if n["role"]=="Slider"}
                        assert sliders == {"X":("horizontal",None),"Y":("horizontal","vertical")}
            if case == "TreeStates":
                frames = [s["elements"] for s in result["steps"] if s["action"] == "tree"]
                roots = [n for frame in frames for n in frame if n["role"] == "Tree"]
                assert len(roots) == 4 and all(n["ariaMultiselectable"] for n in roots)
                items = [n for frame in frames for n in frame if n["role"] == "TreeItem"]
                assert [n["label"] for n in items] == ["Parent", "Parent", "Parent", "Child", "Parent"]
                assert [(n["level"], n["posInSet"], n["setSize"]) for n in items if n["label"] == "Parent"] == [(1, 1, -1)] * 4
                assert items[3]["level"] == 2 and items[3]["disabled"]
                assert [n["checked"] for n in items] == ["mixed", "mixed", "mixed", None, "mixed"]
                for name in ("selected", "expanded"):
                    assert [n[name] for n in items] == [None, False, True, None, None]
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
