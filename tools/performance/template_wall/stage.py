"""Stage isolated Cargo packages without modifying the framework workspace."""
from pathlib import Path
import json
import shutil

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]


def path(p):
    return json.dumps(p.resolve(strict=True).as_posix(), ensure_ascii=False)


def stage(folder, name, main, dependencies, extra=""):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "src").mkdir(exist_ok=True)
    (folder / "src/main.rs").write_text(main, encoding="utf8", newline="\n")
    packages = "".join(f"{p} = {{ path = {path(REPO / 'crates' / p)} }}\n" for p in dependencies)
    manifest = f"""[workspace]
[package]
name = "{name}"
version = "0.1.0"
edition = "2024"
publish = false

[profile.release]
strip = true

[dependencies]
{packages}{extra}
"""
    (folder / "Cargo.toml").write_text(manifest, encoding="utf8", newline="\n")
    if not (folder / "Cargo.lock").exists():
        shutil.copy2(REPO / "Cargo.lock", folder / "Cargo.lock")


def compiler(folder):
    stage(folder, "rv-wall-compile", (HERE / "compile.rs").read_text(encoding="utf8"),
          ["ruvue-backend-ruvis", "ruvue-build", "ruvue-compiler"])


def host(folder, seed, ruvis, *, skia=False):
    extra = f"""
ruvis = {{ path = {path(ruvis)} }}

[build-dependencies]
ruvue-build = {{ path = {path(REPO / 'crates/ruvue-build')} }}

[features]
default = ["dynamic-view"]
wall-skia = []
dynamic-view = []
full = []
gles = ["ruvue/gles"]
texture-d3d11 = []
texture-tree = []

[package.metadata.ruvue]
entry = "src/App.rv"
runtime.engine = "native"
renderer.backend = "software"

[patch."https://github.com/zz-ai-creator/Ruvis.git"]
ruvis = {{ path = {path(ruvis)} }}
"""
    if skia:
        extra = extra.replace('default = ["dynamic-view"]', 'default = ["dynamic-view", "wall-skia"]')
        extra = extra.replace("wall-skia = []", 'wall-skia = ["ruvis/ui", "ruvis/skia-bundle"]')
    stage(folder, "rv-wall-host", "ruvue::app!();\n", ["ruvue", "ruvue-runtime"], extra)
    for src, dst in [(seed / "src/App.rv", "src/App.rv"), (HERE / "build.rs", "build.rs"),
                     (HERE / "probe.inc", "src/probe.inc")]:
        shutil.copy2(src, folder / dst)
