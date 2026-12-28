"""Audit a standalone Rust application from its generated host through teardown."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
ENGINES = re.compile(r"quickjs|ruvue[-_]v8|(?:^|[^a-z0-9])(?:lib)?v8(?:[.\s_-]|$)", re.I)
SOURCE = """<template><window width="240px" height="120px">
<div><button @click="add()">Add</button><text>Count {{ state }}</text></div>
</window></template>
<script lang="rust">
type State = i32;
fn add(n: &mut State) { *n += 1; }
</script>
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cache", type=Path, help="Optional previously populated Cargo cache")
    args = parser.parse_args()
    cli, out = args.cli.resolve(), args.output.resolve()
    out.mkdir(parents=True)
    cache = args.cache.resolve() if args.cache else out / "cache"
    env = dict(os.environ, RUVUE_CACHE_DIR=str(cache), RUVUE_VM_AUDIT="1")
    env.pop("RUVUE_OUTPUT_DIR", None)
    env.pop("RUVUE_VIEW_STDIN", None)
    env.pop("RUVUE_VIEW_WATCH", None)
    entry = out / "App.rv"
    entry.write_text(SOURCE)
    steps = out / "test.json"
    steps.write_text(json.dumps([{"assertVisible": "Count 0"}, {"click": "Add"},
                                 {"assertVisible": "Count 1"}]))

    def run(name, *args, reject=False, cwd=out, payload=None):
        process = subprocess.run(args, cwd=cwd, capture_output=True, timeout=600, input=payload,
                                 env=env if payload is None else dict(env, RUVUE_VIEW_STDIN="1"))
        (out / (name + ".out")).write_bytes(process.stdout)
        (out / (name + ".log")).write_bytes(process.stderr)
        assert bool(process.returncode) == reject, (name, process.stderr[-500:], process.stdout[-500:])
        return process.stdout.decode()

    def audit(name, expected):
        lines = (out / (name + ".log")).read_text(encoding="utf-8").splitlines()
        events = [line for line in lines if line.startswith("ruvue-vm ")]
        assert events == expected, (name, events)

    counts = {}
    for action in ("test", "build"):
        flags = ["--scenario", steps] if action == "test" else []
        # Start with no engine override. An explicit native request must select
        # the very same host, not mask a default path which links an engine.
        data = json.loads(run(action, cli, action, entry, *flags, "--json"))
        assert data["engine"] == "native" and data["behavior"] == "rust"
        explicit = json.loads(run(action + "-native", cli, action, entry, *flags,
                                  "--engine", "native", "--json"))
        assert explicit["ok"] and explicit["executable"] == data["executable"]
        assert explicit["engine"] == "native" and not explicit["requiresVm"]
        assert data["ok"] and data["execution"] == "rust-view" and not data["requiresVm"]
        binary = Path(data["executable"])
        folder = binary.parent
        manifest = tomllib.loads((folder / "Cargo.toml").read_text())
        package = manifest["package"]["name"]
        graph = run(action + "-features", "cargo", "tree", "--locked", "-e", "features", cwd=folder)
        deps = run(action + "-deps", "cargo", "tree", "--locked", "-e", "normal", cwd=folder)
        build_deps = run(action + "-build-deps", "cargo", "tree", "--locked",
                         "-e", "normal,build", cwd=folder)
        link = run(action + "-link", "cargo", "rustc", "--locked", "-vv",
                   "--target-dir", cache / "ruvis/cargo", "--", "--print", "link-args", cwd=folder)
        for log in (graph, deps, build_deps, link):
            assert not ENGINES.search(log), ENGINES.search(log)
        assert "ruvue-runtime" in deps and "libruvue_runtime-" in link and "libruvis-" in link
        # Launch the freshly linked executable, with its paired view for desktop.
        linked = cache / "ruvis/cargo/debug" / (package + binary.suffix)
        if action == "build":
            shutil.copy2(data["view"], linked.with_suffix(".rvui"))
            run("desktop", linked, "--smoke")
            audit("desktop", ["ruvue-vm mount 0", "ruvue-vm unmount 0"])
        else:
            wire = json.loads(run("emit", cli, "emit", entry, "--engine", "native", "--json"))["view"]
            wire["mode"] = "inspect"
            request = {"command": "test", "scenario": str(steps), "theme": "light", "scale": 1}
            actual = json.loads(run("input", linked, json.dumps(request), payload=json.dumps(wire).encode()))
            assert len(actual["steps"]) == 3 and all(step["ok"] for step in actual["steps"])
            audit("input", ["ruvue-vm mount 0", "ruvue-vm unmount 0"])
        counts[action] = len(link)

    mixed = out / "mixed"
    shutil.copytree(ROOT / "apps/cli/tests/fixtures/rust/mixed/lazy", mixed)
    error = run("reject", cli, "context", "App.rv", "--engine", "native", "--json",
                cwd=mixed, reject=True)
    diagnostic = json.loads(error)["diagnostics"][0]
    assert diagnostic["code"] == "RV9003"
    assert "Panel.rv requires quickjs or v8" in diagnostic["message"]
    assert [Path(p).name for p in diagnostic["chain"]] == ["App.rv", "Panel.rv"]
    assert Path(diagnostic["file"]).name == "Panel.rv"
    assert diagnostic["line"] > 1 and "Rust" in diagnostic["suggestion"]
    for vm in ("quickjs", "v8"):
        config = json.loads(run(vm, cli, "build", "App.rv", "--engine", vm, "--json", cwd=mixed))
        assert config["requiresVm"] and config["ok"]
        run(vm + "-desktop", config["executable"], "--smoke")
        audit(vm + "-desktop", ["ruvue-vm create", "ruvue-vm mount 1", "ruvue-vm unmount 1"])
    print("No VM in native build/test, mixed controls observed", counts)


if __name__ == "__main__":
    main()
