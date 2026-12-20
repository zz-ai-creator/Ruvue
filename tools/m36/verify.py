from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
cli = Path(sys.argv[1]).resolve()
core = Path(sys.argv[2]).resolve() / "crates/rv-explorer-core"
source = (here / "Rows.rv").read_text()
steps = json.loads((here / "rows.json").read_text())


def run(*args, error=None):
    result = subprocess.run(args, capture_output=True, encoding="utf8")
    if error is not None:
        assert result.returncode and error in result.stdout + result.stderr, result
    elif result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def scenario(code, checks):
    entry.write_text(code)
    test.write_text(json.dumps(checks))
    report = json.loads(run(cli, "test", *project, "--scenario", test, "--engine", "native", "--json"))
    assert report["ok"] and not report["requiresVm"] and len(report["steps"]) == len(checks)
    return report


with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    app = Path(tmp)
    entry = app / "src/App.rv"
    entry.parent.mkdir()
    test = app / "steps.json"
    manifest = app / "Cargo.toml"
    project = ["--manifest-path", manifest]
    manifest.write_text(f"""[workspace]
[package]
name="foreign-rows"
version="0.1.0"
edition="2024"
[package.metadata.ruvue]
entry="src/App.rv"
[package.metadata.ruvue.runtime]
engine="native"
[dependencies]
ruvue={{path="{root.as_posix()}/crates/ruvue",default-features=false}}
explorer={{package="rv-explorer-core",path="{core.as_posix()}"}}
[build-dependencies]
ruvue-build={{path="{root.as_posix()}/crates/ruvue-build"}}
""")
    (app / "build.rs").write_text("fn main() -> ruvue_build::Result<()> {ruvue_build::compile_rust()}")
    (app / "src/main.rs").write_text("ruvue::app!();")
    first = scenario(source, steps)
    changed = source.replace("{{ r.title }}", "{{ r.id }}") + "\n<style>text { color: blue; }</style>"
    second = scenario(changed, [{"assertVisible": "row1"}, *steps[1:]])
    assert first["executable"] == second["executable"] and second["cached"], second
    assert not second["rebuilt"]
    print("native view and cache passed", flush=True)
    for before, after, error in [
        ("path: String", "path as title: String", "Duplicate projected"),
        ("<text>{{ r.title }}</text>", '<input v-model="r.title"/>', "writable non-key"),
        ("{{ link.name }}", "{{ link.active }}", "active"),
        (source.splitlines()[1], "", "view_columns!"),
    ]:
        entry.write_text(source.replace(before, after))
        run(cli, "check", *project, "--json", error=error)
    print("negative contracts passed", flush=True)
    os.environ.setdefault("CARGO_TARGET_DIR", str(root / "target/m36-cargo"))
    entry.write_text(source)
    run("cargo", "check", *project)
    entry.write_text(source.replace("name as title", "missing as title"))
    run("cargo", "check", *project, error="no field")
    print("Cargo and stale field rejection passed")
