"""Run a real Cargo application against a separately compiled Rust component crate."""
import argparse
import json
import os
import runpy
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--mixed", action="store_true")
parser.add_argument("--parity", type=Path, help="Capture the three ClearField consumers in a fresh directory")
parser.add_argument("--composition", action="store_true")
args = parser.parse_args()
cli = args.cli.resolve()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def run(path, *cmd, ok=True):
    result = subprocess.run([str(cli), *cmd, "--json"], cwd=path, capture_output=True,
                            encoding="utf-8", errors="replace")
    assert (result.returncode == 0) == ok, (cmd, result.stderr[-1500:], result.stdout[-1500:])
    return json.loads(result.stdout)


def nested_event_budget(app, sync):
    # Three script calls, each followed by one Rust Ping and 339 unobserved
    # events. The first call adds one or two, reaching 1024 or 1025 per click.
    relay = app / "src/Relay.rv"
    base = (sync / "Relay.rv").read_text()
    try:
        for extra in (1, 2):
            source = base.replace("enum Emit { Ping }", "enum Emit { Ping, Spare }").replace(
                "->Emit {self.visits+=1;Emit::Ping}", """->Vec<Emit> {
        let count = 339 + if self.visits % 3 == 0 { EXTRA } else { 0 };
        self.visits += 1;
        let mut events = vec![Emit::Ping];
        for _ in 0..count { events.push(Emit::Spare); }
        events
    }""".replace("EXTRA", str(extra)))
            write(relay, source)
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine, ok=extra == 1)
                if extra == 1:
                    assert len(result["steps"]) == 5 and all(s["ok"] for s in result["steps"])
                else:
                    assert "Component action event limit exceeded" in str(result["diagnostics"]), result
                print("nested event budget", engine, 1023 + extra, flush=True)
    finally:
        write(relay, base)


def clear_field_parity(app, entry, mixed, output):
    from PIL import Image, ImageChops
    output.mkdir(parents=True)
    original = json.loads((mixed / "test.json").read_text())
    report = []
    for theme in ("light", "dark"):
        for scale in (1, 2):
            baseline = None
            for parent, engines in [("Native", ["native"]), ("App", ["quickjs", "v8"]),
                                    ("Plain", ["quickjs", "v8"])]:
                write(entry, (mixed / f"{parent}.rv").read_text()
                      .replace("crate::views", "kit::views")
                      .replace('ClearField from "./ClearField.rv"', '{ ClearField } from "kit"'))
                for engine in engines:
                    key = f"{theme}-{scale}-{parent}-{engine}"
                    folder = output / key
                    folder.mkdir()
                    opts = ("--theme", theme, "--scale", str(scale), "--engine", engine)
                    tree = run(app, "tree", *opts)
                    write(folder / "tree.json", json.dumps(tree))
                    steps, frames = [], []
                    for i, step in enumerate(original):
                        steps.append(step)
                        if i in (1, 4, 8, 12, 14):
                            path = folder / f"{i}.png"
                            steps.extend([{"inspect":"Name"}, {"inspect":"Clear"}, {"screenshot":str(path)}])
                            frames.append(path)
                    write(app / "test.json", json.dumps(steps))
                    result = run(app, "test", *opts)
                    write(folder / "result.json", json.dumps(result))
                    assert result["engine"] == tree["engine"] == engine
                    assert result["requiresVm"] == tree["requiresVm"] == (engine != "native")
                    assert len(result["steps"]) == len(steps)
                    trace = [s for s in result["steps"] if s["action"] != "screenshot"]
                    current = tree["elements"], trace, result["events"], frames
                    if baseline is None:
                        baseline = current
                    checks = dict(zip(("tree", "trace", "events"),
                                      (a == b for a, b in zip(current[:3], baseline[:3]))))
                    for path, ref in zip(frames, baseline[3], strict=True):
                        with Image.open(path) as a, Image.open(ref) as b:
                            equal = a.size == b.size and a.convert("RGBA").tobytes() == b.convert("RGBA").tobytes()
                            if not equal and a.size == b.size:
                                ImageChops.difference(a.convert("RGB"), b.convert("RGB")).save(
                                    path.with_suffix(".diff.png"))
                            checks[path.stem] = equal
                    report.append({"case":key, "checks":checks})
                    write(output / "report.json", json.dumps(report, indent=2))
                    print(key, [k for k, passed in checks.items() if not passed], flush=True)
    assert len(report) == 20 and all(all(row["checks"].values()) for row in report)


with tempfile.TemporaryDirectory(prefix="ruvue-library-") as tmp:
    root = Path(tmp)
    trace = runpy.run_path(str(ROOT / "tools/check-rust-view.py"))
    wrapper = root / ("trace.exe" if os.name == "nt" else "trace")
    write(root / "trace.rs", trace["WRAPPER"])
    subprocess.run(["rustc", "--edition=2024", root / "trace.rs", "-o", wrapper], check=True)
    log = root / "units.log"
    os.environ.update(RUSTC_WRAPPER=str(wrapper), TRACE_FILE=str(log))
    app, kit = root / "app", root / "kit"
    write(root / "Cargo.toml", '[workspace]\nmembers=["app","kit"]\nresolver="3"\n')
    write(kit / "Cargo.toml", f"""[package]
name="real-kit"
version="0.1.0"
edition="2024"
[features]
accent=[]
[dependencies]
ruvue-runtime={{path="{(ROOT / 'crates/ruvue-runtime').as_posix()}"}}
kit_json={{package="serde_json",version="1"}}
[package.metadata.ruvue.components]
Counter="src/Widget.rv"
EditorField="src/Field.rv"
Modal="src/Modal.rv"
""")
    write(kit / "src/lib.rs", '''fn private_value() -> i32 {
    kit_json::from_str(if cfg!(feature="accent") {"41"} else {"9"}).unwrap()
}
include!("../ruvue-generated/views.rs");
''')
    fixtures = ROOT / "apps/cli/tests/fixtures/rust"
    write(kit / "src/Field.rv", (fixtures / "controlled/Line.rv").read_text(encoding="utf-8"))
    write(kit / "src/Modal.rv", (fixtures / "package/Modal.rv").read_text(encoding="utf-8"))
    widget = kit / "src/Widget.rv"
    write(widget, '''<template><div><Private/><slot/><button @click="advance()">{{ label }} {{ count }}</button></div></template>
<script lang="rust">
use crate::views::Private;
struct Props { label: String }
struct State { count:i32 }
fn init()->State {State{count:crate::private_value()}}
impl State { fn advance(&mut self){self.count+=1;} }
</script>
<style scoped>button { height:32px; }</style>''')
    write(kit / "src/Private.rv", '<template><text>From library</text></template>')
    write(app / "Cargo.toml", '''[package]
name="consumer"
version="0.1.0"
edition="2024"
[dependencies]
kit={package="real-kit",path="../kit",features=["accent"]}
[package.metadata.ruvue]
entry="src/App.rv"
scenario="test.json"
''')
    write(app / "src/main.rs", 'fn main() {}')
    entry = app / "src/App.rv"
    if args.composition:
        cases = ROOT / "tools/m37"
        with (kit / "Cargo.toml").open("a", encoding="utf-8") as out:
            out.write('Panel="src/Panel.rv"\n')
        write(kit / "src/Panel.rv", (cases / "Panel.rv").read_text())
        write(entry, (cases / "App.rv").read_text())
        run(kit, "prepare")
        contracts = run(app, "context")["components"]
        panels = [api for path, api in contracts.items() if Path(path).name == "Panel.rv"]
        assert len(panels) == 1, contracts
        panel = panels[0]
        assert panel["slots"] == ["default", "title"], panel
        assert set(panel["props"]) == {"label"} and panel["props"]["label"]["required"]
        assert panel["rustNames"]["emits"] == {"changed": "Changed"}
        assert set(panel["exposed"]) == {"total"} and not panel["models"]
        assert "count" not in json.dumps(panel)
        print("Public panel contract", panel, flush=True)
        tree = run(app, "tree")
        groups = {e["label"]: e["bounds"] for e in tree["elements"] if e.get("role") == "Group"}
        assert set(groups) == {"Consumer", "Library"}
        assert groups["Consumer"]["width"] == 280 and groups["Library"]["width"] == 440
        assert groups["Consumer"]["height"] == 120 and groups["Library"]["height"] == 100, groups
        buttons = {e["label"]: e["bounds"] for e in tree["elements"] if e.get("role") == "Button"}
        assert buttons["Parent 10"]["y"] - buttons["Advance 0"]["y"] == 34
        scenario = (cases / "test.json").read_text()
        write(app / "test.json", scenario)
        result = run(app, "test")
        assert not result["requiresVm"] and len(result["steps"]) == len(json.loads(scenario))
        assert all(step["ok"] for step in result["steps"])
        original = entry.read_text()
        write(entry, original.replace("#title", "#missing"))
        failed = run(app, "check", "--ui", ok=False)["diagnostics"]
        error = failed[0]
        assert error["code"] == "RV9001" and "Unknown slot missing" in error["message"], failed
        assert Path(error["file"]).name == entry.name and error["line"] == 8, failed
        assert entry.read_bytes()[error["byte"]:].startswith(b"#missing"), failed
        print("cross-package composition", len(result["steps"]), flush=True)
        events = ROOT / "tools/events"
        with (kit / "Cargo.toml").open("a", encoding="utf-8") as out:
            out.write('LiveField="src/LiveField.rv"\n')
        write(kit / "src/LiveField.rv", (events / "LiveField.rv").read_text())
        with (kit / "Cargo.toml").open("a", encoding="utf-8") as out:
            out.write('ControlledField="src/ControlledField.rv"\n')
        write(kit / "src/ControlledField.rv", (events / "ControlledField.rv").read_text())
        run(kit, "prepare")
        write(entry, (events / "LiveParent.rv").read_text().replace("crate::views::LiveField", "kit::views::LiveField"))
        api = {item["name"]: item for item in run(app, "exports", "kit")["exports"]}
        assert api["LiveField"]["api"]["rustAbi"]["eventObjects"]["change"] == [0, "InputEvent"]
        write(app / "test.json", (events / "liveparent.json").read_text())
        for flags in ([], ["--release"]):
            result = run(app, "test", *flags)
            assert result["engine"] == "native" and not result["requiresVm"]
            assert len(result["steps"]) == 6 and all(step["ok"] for step in result["steps"])
            print("cross-package live events", result["execution"], len(result["steps"]), flush=True)
        write(entry, (events / "ControlledParent.rv").read_text().replace(
            "crate::views::ControlledField", "kit::views::ControlledField"))
        assert api["ControlledField"]["api"]["rustAbi"]["eventRecords"]["change"] == ["edited", "value"]
        steps = json.loads((events / "controlledparent.json").read_text())
        steps.insert(steps.index({"type": "B"}), {"type": "X"})
        write(app / "test.json", json.dumps(steps))
        for flags, execution in (([], "rust-view"), (["--release"], "static-rust")):
            result = run(app, "test", *flags)
            assert result["engine"] == "native" and not result["requiresVm"]
            assert result["execution"] == execution
            assert len(result["steps"]) == len(steps) == 10 and all(step["ok"] for step in result["steps"])
            print("cross-package model events", execution, len(result["steps"]), flush=True)
        raise SystemExit(0)
    if args.mixed or args.parity:
        mixed = fixtures / "mixed"
        with (kit / "Cargo.toml").open("a", encoding="utf-8") as out:
            out.write('ClearField="src/ClearField.rv"\n')
        write(kit / "src/ClearField.rv", (mixed / "ClearField.rv").read_text())
        run(kit, "prepare")
        if args.parity:
            clear_field_parity(app, entry, mixed, args.parity.resolve())
            raise SystemExit(0)
        def measure(test, scenario, engine, *, checkpoints=(), callbacks=None):
            wire = run(app, "emit", "--engine", engine)["view"]
            wire["mode"] = "inspect"
            result = subprocess.run([test["executable"], '{"command":"measure","theme":"light","scale":1}'],
                                    env=dict(os.environ, RUVUE_VIEW_WATCH="1", RUVUE_TRACE="1"),
                                    input=json.dumps(wire) + "\n" + json.dumps(json.loads(scenario)) + "\n",
                                    capture_output=True, text=True, timeout=90)
            assert not result.returncode, result.stderr[-900:]
            _, rows, done = map(json.loads, result.stdout.splitlines())
            calls = [row["trace"]["worker"]["native"]["vmCalls"] for row in rows]
            sizes = [row["trace"]["worker"]["native"]["vmResponseBytes"] for row in rows]
            packets = [row["trace"]["worker"]["native"]["vmPackets"] for row in rows]
            profiles = [row["trace"]["worker"]["native"] for row in rows]
            for i, (action, profile) in enumerate(zip(json.loads(scenario), profiles, strict=True)):
                assert profile["hostCallbacks"] == (callbacks or {}).get(i, 0), profile
                if not profile["hostCallbacks"]:
                    assert profile["hostElapsedNs"] == 0, profile
                if not profile["vmCalls"]:
                    assert profile["vmElapsedNs"] == 0, profile
                if not profile["vmJobCheckpoints"]:
                    assert profile["vmJobsNs"] == 0, profile
                if profile["hostCallbacks"]:
                    assert profile["vmElapsedNs"] >= profile["hostElapsedNs"], profile
                    print("Bridge timing", engine, action, profile["hostCallbacks"],
                          profile["hostElapsedNs"], profile["vmElapsedNs"], flush=True)
                assert profile["vmJobCheckpoints"] == int(i in checkpoints), profile
                assert (profile["vmArgumentBytes"] > 0) == (profile["vmCalls"] > 0), profile
                if action.get("click") == "Clear" or action.get("key") == "Enter":
                    assert profile["componentEvents"] == profile["componentListeners"] == 1, profile
                    assert profile["vmCalls"] == (0 if engine == "native" else profile["vmJobCheckpoints"] + 1), profile
            assert done["done"]
            return calls, sizes, packets

        for parent, engines in [("Native", ["native"]), ("App", ["quickjs", "v8"]),
                                ("Plain", ["quickjs", "v8"]), ("Timer", ["quickjs", "v8"]),
                                ("Async", ["quickjs", "v8"]),
                                ("Batch", ["quickjs", "v8"])]:
            case = parent.lower() if parent in ("Timer", "Async", "Batch") else "test"
            scenario = (mixed / f"{case}.json").read_text()
            write(app / "test.json", scenario)
            expected = {"timer": (3, 8, 12, 14, 16), "async": (4, 8), "batch": (1, 3, 5)}.get(case, (7, 13))
            calls_per_action = 2 if case == "async" else 1
            write(entry, (mixed / f"{parent}.rv").read_text()
                  .replace("crate::views", "kit::views")
                  .replace('ClearField from "./ClearField.rv"', '{ ClearField } from "kit"'))
            for engine in engines:
                test = run(app, "test", "--engine", engine)
                assert len(test["steps"]) == len(json.loads(scenario))
                calls, sizes, packets = measure(test, scenario, engine, checkpoints=expected if case == "async" else ())
                assert packets == [int(n > 0) for n in calls], (calls, packets)
                print(parent, engine, calls, sizes, flush=True)
                assert max(sizes) < 128, "Unchanged state crossed the VM boundary"
                assert calls == [
                    calls_per_action if engine != "native" and i in expected else 0
                    for i in range(len(test["steps"]))
                ]
            if case == "async":
                write(entry, entry.read_text().replace("Promise.resolve(value)", 'Promise.reject("denied")'))
                for engine in engines:
                    failure = run(app, "test", "--engine", engine, ok=False)
                    assert "Script action rejected: denied" in str(failure["diagnostics"]), failure["diagnostics"]
        reverse = mixed / "reverse"
        write(entry, (reverse / "App.rv").read_text())
        write(app / "test.json", (reverse / "test.json").read_text())
        counter = (reverse / "Counter.rv").read_text()
        for lang in ("ts", "js"):
            if lang == "js":
                counter = counter.replace('lang="ts"', 'lang="js"').replace(
                    "defineProps<{label:string}>()", "defineProps({label:String})")
            write(app / "src/Counter.rv", counter)
            failure = run(app, "check", "--engine", "native", ok=False)
            assert "Counter.rv requires quickjs or v8" in str(failure["diagnostics"])
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == 15
                print("Rust parent", lang, engine, len(result["steps"]), flush=True)
        defaults = mixed / "defaults"
        write(entry, (defaults / "App.rv").read_text())
        write(app / "test.json", (defaults / "test.json").read_text())
        for file in ("Caption.rv", "CaptionJs.rv"):
            write(app / "src/Caption.rv", (defaults / file).read_text())
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert result["behavior"] == "mixed" and len(result["steps"]) == 8
                print("optional props", file, engine, len(result["steps"]), flush=True)
                host = Path(result["executable"])
                before = trace["fingerprint"](host)
                caption = app / "src/Caption.rv"
                original = (defaults / file).read_text()
                steps = (defaults / "test.json").read_text()
                updated = original.replace(" direct ", " updated ")
                scenario = json.loads(steps.replace(" direct ", " updated "))
                for kind in ("template", "css"):
                    if kind == "css":
                        updated += "\n<style scoped>text { color: #234567; }</style>\n"
                        scenario[1] = {"assertStyle": {"label": scenario[1]["assertVisible"], "color": "#234567"}}
                    write(caption, updated)
                    write(app / "test.json", json.dumps(scenario))
                    log.write_bytes(b"")
                    edited = run(app, "test", "--engine", engine)
                    units = [s for s in log.read_text().splitlines() if s.endswith(" false")]
                    assert not units, units
                    assert edited["cached"] and len(edited["steps"]) == 8
                    assert Path(edited["executable"]) == host and before == trace["fingerprint"](host)
                    print("Zero rustc units and links", file, engine, kind, flush=True)
                write(caption, original)
                write(app / "test.json", steps)
            write(entry, (defaults / "App.rv").read_text().replace(' :label="label"', ''))
            failure = run(app, "check", "--engine", "quickjs", ok=False)
            assert "Missing prop label" in str(failure["diagnostics"]), failure["diagnostics"]
            write(entry, (defaults / "App.rv").read_text())
        for suite, count in (("models", 31), ("model-sync", 21)):
            models = mixed / suite
            write(app / "test.json", (models / "test.json").read_text())
            for lang in ("ts", "js"):
                for file in models.glob("*.rv"):
                    source = file.read_text()
                    if lang == "js":
                        source = (source.replace('lang="ts"', 'lang="js"')
                                  .replace("defineProps<{label:string}>()", "defineProps({label:String})")
                                  .replace("defineModel<string>", "defineModel")
                                  .replace("computed<string>", "computed")
                                  .replace("defineModel<boolean>", "defineModel"))
                    write(app / "src" / file.name, source)
                for engine in ("quickjs", "v8"):
                    result = run(app, "test", "--engine", engine)
                    assert result["requiresVm"] and len(result["steps"]) == count
                    print(suite, lang, engine, len(result["steps"]), flush=True)
                if suite == "model-sync":
                    field = app / "src/Field.rv"
                    aliased = field.read_text().replace(
                        'const append = () => draft.value += "x"',
                        'const append = () => { const local = draft; return local["value"] += "x" }'
                    ).replace('const second = (draft.value += "y")', '''const state = draft
  let keys = 0
  const second = (state[++keys && "value"] += "y")
  if (keys !== 1) throw Error("repeated key evaluation")''')
                    write(field, aliased)
                    for engine in ("quickjs", "v8"):
                        result = run(app, "test", "--engine", engine)
                        assert len(result["steps"]) == count
                        print("Aliased model", lang, engine, count, flush=True)
                    write(field, aliased.replace("const local = draft", "let local; local = draft"))
                    for engine in ("quickjs", "v8"):
                        result = run(app, "test", "--engine", engine)
                        assert len(result["steps"]) == count
                        print("Reassigned model", lang, engine, count, flush=True)
        context = mixed / "context"
        for file in context.glob("*.rv"):
            write(app / "src" / file.name, file.read_text())
        write(app / "test.json", (context / "test.json").read_text())
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 24
            calls, _, _ = measure(result, (context / "test.json").read_text(), engine)
            # Rename with a subscriber, freeze, rename without a subscriber, thaw.
            assert calls[15:23] == [2, 0, 0, 2, 0, 1, 0, 2], calls
            print("script context through Rust slots", engine, len(result["steps"]), flush=True)
        native_context = mixed / "native-context"
        for file in native_context.glob("*.rv"):
            write(app / "src" / file.name, file.read_text())
        write(app / "test.json", (native_context / "test.json").read_text())
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 26
            print("Rust and script context", engine, len(result["steps"]), flush=True)
        panel = (native_context / "Panel.rv").read_text()
        for bad, message in [('ref(false)', 'Wrong context type for provide_title'),
                             ('{ value: "object" }', 'Expected a scalar ref for context title')]:
            source = (panel.replace('ref("Inside")', bad) if bad == 'ref(false)'
                      else panel.replace('provide("title", own)', f'provide("title", {bad})'))
            write(app / "src/Panel.rv", source)
            failure = run(app, "check", "--engine", "quickjs", ok=False)
            assert message in str(failure["diagnostics"]), failure["diagnostics"]
        write(app / "src/Panel.rv", panel)
        for suite, count in (("lifetime", 20), ("keyed", 37)):
            lifetime = mixed / suite
            for file in lifetime.glob("*.rv"):
                write(app / "src" / file.name, file.read_text())
            write(app / "test.json", (lifetime / "test.json").read_text())
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == count
                print(suite, engine, len(result["steps"]), flush=True)
        sync = mixed / "sync"
        for file in sync.glob("*.rv"):
            write(app / "src" / file.name, file.read_text())
        write(app / "test.json", (sync / "test.json").read_text())
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 5
            assert result["behavior"] == "mixed" and result["execution"] == "rust-view"
            print("TS -> JS -> Rust -> JS synchronous loop", engine, flush=True)
        failure = run(app, "test", "--engine", "native", ok=False)
        assert "requires quickjs or v8" in str(failure["diagnostics"]), failure["diagnostics"]
        nested_event_budget(app, sync)
        pulse = app / "src/Pulse.rv"
        original = pulse.read_text()
        write(pulse, original.replace('notify("tick")', 'const send = notify; send("tick")')
              .replace("() => fire()", "() => { const invoke = fire; return invoke() }"))
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert len(result["steps"]) == 5
            print("Aliased synchronous loop", engine, flush=True)
        write(pulse, original.replace('notify("tick")', 'let send; send = notify; send("tick")')
              .replace("() => fire()", "() => { let invoke; invoke = fire; return invoke() }"))
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert len(result["steps"]) == 5
            print("Reassigned synchronous loop", engine, flush=True)
        routed = original.replace('notify("tick")', '''const port = { send: notify }
  port.send("tick")
  if (this.id !== 7) throw Error("lost receiver")''').replace("() => fire()", """() => {
  let reads = 0
  const methods = { id: 7, fire, get chosen() { reads++; return this.fire },
                    check() { return this.id } }
  const key = "chosen"
  if (methods.check() !== 7) throw Error("lost fallback receiver")
  let keys = 0
  const result = methods[++keys && key]()
  if (reads !== 1 || keys !== 1) throw Error("member evaluated repeatedly")
  return result
}""")
        write(pulse, routed)
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert len(result["steps"]) == 5
            print("Member synchronous loop", engine, flush=True)
        write(pulse, original.replace('notify("tick"); return total.value',
              'return [1].map(() => { notify("tick"); return total.value })[0]'))
        for engine in ("quickjs", "v8"):
            failure = run(app, "test", "--engine", engine, ok=False)
            assert "iteration callback cannot suspend" in str(failure["diagnostics"]), failure
        write(pulse, original.replace('notify("tick"); return total.value',
              'for (const name of ["tick"].map(x => x)) notify(name); return total.value'))
        for engine in ("quickjs", "v8"):
            assert len(run(app, "test", "--engine", engine)["steps"]) == 5
        write(pulse, original.replace("const tick = () => fire()", """
function invoke(callback) { const f = callback; return f() }
const forward = fn => invoke(fn)
const tick = () => {
    let n = 0
    if (forward(() => ++n) !== 1 || n !== 1) throw Error("callback replayed")
    return forward(fire)
}"""))
        for engine in ("quickjs", "v8"):
            assert len(run(app, "test", "--engine", engine)["steps"]) == 5
            print("Higher-order callback", engine, flush=True)
        write(pulse, original.replace("const tick = () => fire()", """
function invoke(callback) { const f = callback; return f() }
const forward = fn => invoke(fn)
const tick = () => {
    let count = 0
    const result = forward(() => {
        const a = notify, b = a
        return forward(function() {
            const first = b, second = first
            count++
            second("tick")
            return total.value
        })
    })
    if (count !== 1) throw Error("replayed")
    return result
}"""))
        for engine in ("quickjs", "v8"):
            assert len(run(app, "test", "--engine", engine)["steps"]) == 5
            print("Inline closures", engine, flush=True)
        for variant in (
            "function invoke(box) { return box.fn() } const tick = () => invoke({ fn: fire })",
            "let calls = 0; function make(fn) { calls++; return { fn } } "
            "const tick = () => { const before = calls; const result = make(fire).fn(); "
            'if (calls !== before + 1) throw Error("factory replayed"); return result }',
            "let reads = 0; function make(fn) { return { fn } } "
            'function key() { reads++; return "fn" } '
            "const tick = () => { const before = reads; const result = make(fire)[key()](); "
            'if (reads !== before + 1) throw Error("key replayed"); return result }',
            "let task; function select(fn) { task = fn } "
            "const tick = () => { select(fire); return task() }",
            "function make(fn) { return { id: 7, fn, regular() { return this.id } } } "
            'const tick = () => { const box = make(fire); if (box.regular() !== 7) throw Error("receiver"); return box.fn() }',
        ):
            write(pulse, original.replace("const tick = () => fire()", variant))
            for engine in ("quickjs", "v8"):
                assert len(run(app, "test", "--engine", engine)["steps"]) == 5
                print("Late callback", variant[:12], engine, flush=True)
        write(pulse, original.replace("i<3", "i<1025"))
        for engine in ("quickjs", "v8"):
            failure = run(app, "test", "--engine", engine, ok=False)
            assert "Component action event limit exceeded" in str(failure["diagnostics"]), failure["diagnostics"]
        # Individual segments are under QuickJS's 200ms budget. Three
        # synchronous continuations together must still be interrupted.
        write(pulse, (sync / "Pulse.rv").read_text().replace(
            "const before =", "const until=Date.now()+90; while(Date.now()<until) {} const before ="))
        failure = run(app, "test", "--engine", "quickjs", ok=False)
        assert "interrupted" in str(failure["diagnostics"]), failure["diagnostics"]
        nested = mixed / "nested"
        for file in nested.glob("*.rv"):
            write(app / "src" / file.name, file.read_text())
        write(app / "test.json", (nested / "test.json").read_text())
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 9
            print("TS -> Rust -> TS", engine, len(result["steps"]), flush=True)
        sender = app / "src/Sender.rv"
        write(sender, sender.read_text().replace('emit("sent", "B")', 'emit("sent", 2)'))
        for engine in ("quickjs", "v8"):
            failure = run(app, "test", "--engine", engine, ok=False)
            assert "Script scalar type mismatch" in str(failure["diagnostics"]), failure["diagnostics"]
        helpers = (mixed / "helpers/Sender.rv").read_text()
        write(sender, helpers)
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 9
            print("Synchronous helper chain", engine, len(result["steps"]), flush=True)
        plain = (helpers.replace('lang="ts"', 'lang="js"')
                 .replace('defineProps<{label:string}>()', 'defineProps({label:String})')
                 .replace('defineEmits<{sent:[value:string]}>()', 'defineEmits(["sent"])')
                 .replace(': string', '').replace(': number', ''))
        write(sender, plain)
        for engine in ("quickjs", "v8"):
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 9
            print("JS helper with typed Rust listener", engine, flush=True)
        payloads = mixed / "event-types"
        write(entry, (payloads / "App.rv").read_text())
        write(app / "test.json", (payloads / "test.json").read_text())
        original = (payloads / "Sender.rv").read_text()
        for engine in ("quickjs", "v8"):
            write(sender, original)
            result = run(app, "test", "--engine", engine)
            assert result["requiresVm"] and len(result["steps"]) == 6
            # Removing the typed receiver must neither recompile the host nor
            # make a previously valid, now unobserved JS emission fail.
            host = Path(result["executable"])
            stable = trace["fingerprint"](host)
            write(entry, (payloads / "App.rv").read_text().replace(' @sent="text"', ''))
            scenario = json.loads((payloads / "test.json").read_text())
            write(app / "test.json", json.dumps(scenario[:1] + scenario[2:]))
            log.write_bytes(b"")
            detached = run(app, "test", "--engine", engine)
            assert detached["cached"] and Path(detached["executable"]) == host
            assert len(detached["steps"]) == 5 and stable == trace["fingerprint"](host)
            assert not [s for s in log.read_text().splitlines() if s.endswith(" false")]
            write(entry, (payloads / "App.rv").read_text())
            write(app / "test.json", (payloads / "test.json").read_text())
            for value, message in [('"wrong"', "Script scalar type mismatch"),
                                   ("42, true", "Script event arity mismatch")]:
                write(sender, original.replace('emit("sent", 42)', f'emit("sent", {value})'))
                failure = run(app, "test", "--engine", engine, ok=False)
                assert message in str(failure["diagnostics"]), failure["diagnostics"]
            print("Site-specific event contracts", engine, flush=True)
        write(sender, original.replace('lang="js"', 'lang="ts"')
              .replace('defineEmits(["sent"])', 'defineEmits<{sent:[]}>()'))
        failure = run(app, "check", "--engine", "quickjs", ok=False)
        assert "text requires 1 arguments" in str(failure["diagnostics"]), failure["diagnostics"]
        for suite in ("lazy", "subscriptions"):
            folder = mixed / suite
            for file in folder.glob("*.rv"):
                write(app / "src" / file.name, file.read_text())
            scenario = (folder / "test.json").read_text()
            write(app / "test.json", scenario)
            panel = app / "src/Panel.rv"
            original = panel.read_text()
            for engine in ("quickjs", "v8"):
                write(panel, original)
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == 20
                if suite == "subscriptions":
                    calls, _, packets = measure(result, scenario, engine)
                    # A source change on a hidden/inactive branch needs only
                    # the source action. Active readers refresh and read once.
                    assert calls == [1, 1, 2, 0, 1, 0, 3, 0, 2, 0, 1, 0, 3, 0, 1, 1, 1, 1, 2, 0], calls
                    assert packets == calls, packets
                else:
                    write(panel, original.replace(
                        'const guarded = computed<string>((previous = "") => [previous, n.value].join("/"))',
                        'const guarded = computed<string>(() => { throw Error("bad branch") })'))
                    failure = run(app, "test", "--engine", engine, ok=False)
                    first = failure["diagnostics"][0]
                    assert first["step"] == 4 and "bad branch" in first["message"], first
                print(suite, engine, len(result["steps"]), flush=True)
        write(entry, (fixtures / "refs/App.rv").read_text())
        write(app / "test.json", (fixtures / "refs/test.json").read_text())
        exposed = (mixed / "refs/Counter.rv").read_text()
        for lang in ("ts", "js"):
            counter = app / "src/Counter.rv"
            code = exposed.replace('lang="ts"', f'lang="{lang}"')
            write(counter, code.replace("total: privateCount", "privateCount"))
            failure = run(app, "check", "--engine", "quickjs", ok=False)
            assert "Reference snapshot must match" in str(failure["diagnostics"])
            write(counter, code)
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == 12
                print("Script snapshot", lang, engine, len(result["steps"]), flush=True)
        write(app / "src/Counter.rv", (fixtures / "refs/Counter.rv").read_text())
        reference_steps = (mixed / "refs/test.json").read_text()
        for lang in ("ts", "js"):
            parent = (mixed / "refs/App.rv").read_text().replace('lang="ts"', f'lang="{lang}"')
            if lang == "js":
                parent = parent.replace("computed<string>", "computed")
            for engine in ("quickjs", "v8"):
                write(entry, parent)
                write(app / "test.json", reference_steps)
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == 16
                host = Path(result["executable"])
                stable = trace["fingerprint"](host)
                write(entry, parent.replace(' ref="counter"', ''))
                write(app / "test.json", json.dumps([{"assertVisible":"Observed -1"},
                    {"click":"Increase"}, {"click":"Inspect"}, {"assertVisible":"Read -1"}]))
                log.write_bytes(b"")
                detached = run(app, "test", "--engine", engine)
                assert detached["cached"] and Path(detached["executable"]) == host
                assert len(detached["steps"]) == 4 and stable == trace["fingerprint"](host)
                assert not [s for s in log.read_text().splitlines() if s.endswith(" false")]
                print("Native snapshot", lang, engine, len(result["steps"]), flush=True)
        bridge = mixed / "bridge"
        for file in ("App.rv", "adapter.rs"):
            write(app / "src" / file, (bridge / file).read_text())
        write(app / "test.json", (bridge / "test.json").read_text())
        for lang in ("ts", "js"):
            job = (bridge / "Job.rv").read_text()
            if lang == "js":
                job = job.replace('lang="ts"', 'lang="js"').replace(
                    "defineEmits<{done:[result:string],leave:[]}>()", 'defineEmits(["done","leave"])')
            write(app / "src/Job.rv", job)
            failure = run(app, "check", "--engine", "native", ok=False)
            assert "Job.rv requires quickjs or v8" in str(failure["diagnostics"])
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert result["requiresVm"] and len(result["steps"]) == 21
                print("Native bridge", lang, engine, len(result["steps"]), flush=True)
                measure(result, json.dumps([{"click":"Show"}, {"click":"Inspect"},
                                            {"assertVisible":"Drops 0"}]), engine, callbacks={0:1, 1:1})
        sample = ROOT / "examples/native-bridge"
        source = (sample / "App.rv").read_text()
        write(app / "src/adapter.rs", (sample / "adapter.rs").read_text())
        write(app / "src/Bridge.rv", (mixed / "context/Bridge.rv").read_text())
        write(app / "test.json", (sample / "smoke.json").read_text())
        for mixed_parent in (False, True):
            if mixed_parent:
                source = source.replace('import { on }', 'import Bridge from "./Bridge.rv"\nimport { on }')
                source = source.replace('<text>{{ count }}</text>', '<Bridge><text>{{ count }}</text></Bridge>')
            write(entry, source)
            for engine in ("quickjs", "v8"):
                result = run(app, "test", "--engine", engine)
                assert len(result["steps"]) == 6
                print("Script bridge", mixed_parent, engine, len(result["steps"]), flush=True)
        raise SystemExit(0)
    source = '''<template><window width="360px" height="340px"><div>
      <Editor v-if="visible" label="Value"><text>Owner {{ requests }}</text></Editor>
      <EditorField name="Locked" :model-value="text" @update:modelValue="reject"/>
      <text>Rejected {{ requests }}</text>
      <Modal/>
      <button @click="toggle()">Toggle</button>
    </div></window></template>
<script lang="rust">
use kit::views::Counter as Editor;
use kit::views::{EditorField,Modal};
#[derive(Default)]
struct State { text:String, requests:i32, hidden:bool }
fn visible(s:&State)->bool { !s.hidden }
fn toggle(s:&mut State){ s.hidden = !s.hidden; }
impl State { fn reject(&mut self, _value:String) {self.requests+=1;} }
</script>'''
    write(entry, source)
    write(app / "test.json", (fixtures / "package/test.json").read_text(encoding="utf-8"))
    run(kit, "prepare")
    run(kit, "check")
    run(app, "check")
    api = {item["name"]: item for item in run(app, "exports", "kit")["exports"]}
    assert set(api) == {"Counter","EditorField","Modal"}
    assert api["Counter"]["import"] == "use kit::views::Counter;"
    assert api["EditorField"]["api"]["rustAbi"]["inputs"]["modelValue"] == "String"
    first = run(app, "test")
    host = Path(first["executable"]).parent / "Cargo.toml"
    graph = subprocess.check_output(["cargo","tree","--manifest-path",host,"--locked","-e","normal"],encoding="utf-8")
    assert not any(dep in graph for dep in ["quickjs","ruvue-v8","v8 v"]), graph
    assert first["engine"] == "native" and not first["requiresVm"]
    assert len(first["steps"]) == 38
    for theme, scale in [("light","1"),("light","2"),("dark","1"),("dark","2")]:
        case = run(app, "test", "--theme", theme, "--scale", scale)
        assert len(case["steps"]) == 38 and case["diagnostics"] == [] and not case["requiresVm"]
        print(theme,scale,"38 steps passed")
    generated = kit / "ruvue-generated/views.rs"
    fingerprint = trace["fingerprint"]
    stable = [fingerprint(generated), fingerprint(Path(first["executable"]))]
    for old, new in [("From library","From kit"), ("32px","38px")]:
        log.write_bytes(b"")
        path = widget if old == "32px" else kit / "src/Private.rv"
        write(path, path.read_text(encoding="utf-8").replace(old,new))
        steps = app / "test.json"
        write(steps, steps.read_text(encoding="utf-8").replace(old,new))
        run(kit, "prepare")
        data = run(app, "test")
        units = [s for s in log.read_text().splitlines() if s.endswith(" false")]
        assert not units, units
        assert data["cached"] and stable == [fingerprint(generated),fingerprint(Path(data["executable"]))]
        print("Zero rustc units and links after",old,"->",new)
    log.write_bytes(b"")
    write(widget, widget.read_text(encoding="utf-8").replace("count+=1","count+=2"))
    write(steps, steps.read_text(encoding="utf-8").replace("Value 42","Value 43"))
    run(kit, "prepare")
    updated = run(app, "test")
    assert not updated["cached"]
    units = [s.split()[0] for s in log.read_text().splitlines() if s.endswith(" false")]
    assert len(units) == 2 and "real_kit" in units and any(u.startswith("ruvue_") for u in units), units
    print("Script edit compiled",units)
    write(entry, source.replace("Counter as", "Private as"))
    assert "does not export" in str(run(app, "check", ok=False))
    write(kit / "src/index.ts", "export { default as Counter } from './Widget.rv'")
    assert "Duplicate export" in str(run(kit, "prepare", ok=False))
    write(kit / "src/index.ts", "export { default as Alternative } from './Widget.rv'")
    run(kit, "prepare")
    write(kit / "src/lib.rs", "pub mod views {}")
    assert "conflicts" in str(run(kit, "prepare", ok=False))
    print("Rust library, Cargo alias, feature, private dependency and private import checks passed")
