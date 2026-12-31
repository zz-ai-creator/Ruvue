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
    manifest = kit / "Cargo.toml"
    valid = manifest.read_text(encoding="utf8")
    write(manifest, valid + '\nCounter="src/Private.rv"\n')
    run(kit, "prepare", ok=False)
    write(manifest, valid + '\nAlternative="src/Private.rv"\n')
    run(kit, "prepare")
    write(kit / "src/lib.rs", "pub mod views {}")
    assert "conflicts" in str(run(kit, "prepare", ok=False))
    print("Rust library, Cargo alias, feature, private dependency and private import checks passed")
