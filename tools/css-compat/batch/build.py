"""Prepare a single test binary from the real CLI-generated native host."""

import json
import os
import runpy
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def update(path, data):
    if not path.exists() or path.read_bytes() != data:
        path.write_bytes(data)


def prepare(cli, folder, fixture, env, static=False):
    folder.mkdir(exist_ok=True, parents=True)
    ruvis = Path(env["RUVIS_PATH"]).resolve(strict=True)
    if (ruvis / "crates/ruvis").is_dir():
        ruvis /= "crates/ruvis"
    entry = folder / "App.rv"

    def emit(source, release=False):
        update(entry, source.encode())
        opts = ["--release", "--console"] if release else []
        data = json.loads(subprocess.check_output([cli, "emit", entry, "--json", *opts], cwd=ROOT, env=env))
        if not data["ok"] or data["engine"] != "native" or data["requiresVm"] or data["behavior"] != "rust":
            raise RuntimeError("Expected a native Rust document")
        if ("view" in data) == release:
            raise RuntimeError("Unexpected output mode from the CLI")
        return data["rust"]

    update(folder / "scenario.rs", (HERE / "scenario.rs").read_bytes())
    modules = []
    if static:
        for i, source in enumerate(fixture):
            modules.append(f"case_{i}")
            # Retain each generated static program. All share one final test binary.
            body = emit(source, release=True) + '\ninclude!("scenario.rs");\ncase_constructor!();\n'
            body += "pub(super) fn render(out: &mut Vec<u32>) { exercise::render(out) }\n"
            update(folder / f"case_{i}.rs", body.encode())
    code = emit(fixture[0])
    code += "".join(f"\nmod {name};" for name in modules)
    entries = ", ".join(f"{name}::render" for name in modules)
    code += f"\nstatic STATIC_CASES: &[fn(&mut Vec<u32>)] = &[{entries}];\n"
    update(folder / "main.rs", (code + 'include!("driver.rs");\n').encode())
    update(folder / "driver.rs", (HERE / "driver.rs").read_bytes())
    manifest = """[workspace]
[package]
name = "ruvue-css-batch"
version = "0.0.0"
edition = "2024"
publish = false
[[bin]]
name = "ruvue-css-batch"
path = "main.rs"
[profile.dev]
debug = 0
[features]
default = ["script"]
script = []
v8 = []
gles = ["ruvis/gles"]
texture-d3d11 = []
texture-tree = []
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
bytemuck = "1"
"""
    manifest += 'ruvis = { features = ["desktop"], path = ' + json.dumps(str(ruvis)) + " }\n"
    for name in ["ruvue-backend-ruvis", "ruvue-build", "ruvue-runtime"]:
        manifest += name + " = { path = " + json.dumps(str(ROOT / "crates" / name)) + " }\n"
    update(folder / "Cargo.toml", manifest.encode())
    # Same rustc unit trace as the existing warm-build acceptance test.
    wrapper = runpy.run_path(str(ROOT / "tools/check-rust-view.py"))["WRAPPER"]
    update(folder / "trace.rs", wrapper.encode())
    suffix = ".exe" if os.name == "nt" else ""
    exe = folder / ("trace" + suffix)
    stamp = folder / "trace.inputs"
    inputs = wrapper.encode() + subprocess.check_output(["rustc", "-vV"], cwd=folder, env=env)
    if not exe.is_file() or not stamp.is_file() or stamp.read_bytes() != inputs:
        subprocess.run(["rustc", "--edition=2021", "trace.rs", "-o", exe], cwd=folder, env=env, check=True)
        stamp.write_bytes(inputs)
    env["RUSTC_WRAPPER"] = str(exe)
    target = env.get("RUVUE_BATCH_TARGET", str(folder / "target"))
    if not (folder / "Cargo.lock").exists():
        subprocess.run(["cargo", "generate-lockfile"], cwd=folder, env=env, check=True)
    flags = ["test", "--no-run"] + (["--release"] if static else [])
    result = subprocess.check_output(
        ["cargo", *flags, "--locked", "--target-dir", target, "--message-format=json-render-diagnostics"],
        cwd=folder,
        env=env,
    )
    binaries = [
        d["executable"]
        for d in map(json.loads, result.splitlines())
        if d.get("executable") and d["profile"]["test"]
    ]
    if len(binaries) != 1:
        raise RuntimeError(binaries)
    return Path(binaries[0])
