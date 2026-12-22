"""Replay event scenarios and check the actual runtime, engine, and every action."""
import argparse
import json
import os
from pathlib import Path
import subprocess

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
    if case not in ("Authored","NamedOn"):
        yield rust, "native", "rust-view", []
        yield rust, "native", "static-rust", ["--release"]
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("ruvis", type=Path)
    parser.add_argument("--case", action="append", choices=("Popover","Movement","DragPoint","DragMods","ContactCapture","Contact","PointerMods","Wheel","ChoiceValue","BeforeValue","EditorParent","ControlledOnce","Controlled","InputVeto","ReactiveCapture","ModelInput","Implicit","SnapshotChoice","Snapshot","Guard","Middle","Related","Composed","Path","Controls","Common","DynamicOn","NamedOn","ObjectOn","ComponentOnce","ComponentEmit","TransitionPseudo","AnimationPseudo","AnimationReduce","AnimationDetach","AnimationHide","AnimationRemove","Transition","AnimationCancel","AnimationSkip","AnimationJump","Scroll", "IntersectScroll", "Intersect", "Observe", "Resize", "Resource", "AutoDrag", "Data", "Capture", "Transfer", "Aria", "Propagation", "Choice", "Commit", "Lazy", "AnchorToggle", "Dialog", "FormData", "FormOwner", "Form", "Reset", "Authored", "SelectParent", "SelectCapture", "SelectEvent", "SelectValidity", "ResetSelect", "ResetChoice", "CheckedDefault", "Radio", "Prevent", "Toggle", "Activation", "SelectionDrag", "Selection", "Clipboard", *KEY_ROUTE, "Boundary", "Pointer", "Edit", "Keys", "Animation"))
    parser.add_argument("--scale", default="1", choices=("1", "1.25", "2"))
    args = parser.parse_args()
    out = OUT / f"scale-{args.scale}"
    out.mkdir(parents=True, exist_ok=True)
    for case in args.case or ["Selection", "Hint", "Boundary", "Pointer", "Edit", "Keys", "Animation"]:
        folder = ROOT / "crates/ruvue-backend-ruvis/tests/fixtures/key-route" if case in KEY_ROUTE else HERE
        scenario = folder / ("modelinput.json" if case=="ReactiveCapture" else "common.json" if case=="Snapshot" else "controls.json" if case=="Guard" else "animationcancel.json" if case=="AnimationRemove" else f"{case.lower()}.json")
        actions = [next(iter(step)) for step in json.loads(scenario.read_text(encoding="utf8"))]
        fixture = {"SelectionDrag":"Selection", "AnimationReduce":"AnimationJump", "AnimationCancel":"AnimationJump", "AnimationSkip":"AnimationJump"}.get(case,case)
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
            print(path.name, len(actions), flush=True)


if __name__ == "__main__":
    main()
