"""Exercise the real renderer without changing the workspace lock."""
import hashlib
import json
import os
import runpy
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[2]
checkout = Path(sys.argv[1]).resolve()
if checkout.name == "ruvis" and checkout.parent.name == "crates":
    checkout = checkout.parents[1]
renderer = checkout / "crates/ruvis"
snapshot = runpy.run_path(str(root / "tools/ruvis_snapshot.py"))
if sys.argv[1] != "pinned" and checkout == snapshot["LOCAL"].resolve():
    print("Ruvis", snapshot["verify_snapshot"](checkout), flush=True)
elif sys.argv[1] != "pinned":
    if (subprocess.check_output(["git", "-C", renderer, "rev-parse", "HEAD"], text=True).strip() != "1e48f5220a5675af9ee790430e84cf640c16cc89"
            or subprocess.check_output(["git", "-C", renderer, "status", "--porcelain", "--", "../../crates", "../../vendor", "../../Cargo.toml", "../../Cargo.lock"])):
        raise RuntimeError("Expected clean pinned Ruvis")
manifest = """[workspace]
[package]
name="event-joint-{variant}"
version="0.0.0"
edition="2024"
[dependencies]
ruvue-runtime={path="../../crates/ruvue-runtime"}
ruvis={%s,default-features=false,features=["ui"]}
[dev-dependencies]
ruvue-compiler={path="../../crates/ruvue-compiler"}
""" % ('git = "https://github.com/zz-ai-creator/Ruvis.git", rev = "1e48f5220a5675af9ee790430e84cf640c16cc89"' if sys.argv[1] == "pinned" else "path=" + json.dumps(renderer.as_posix(), ensure_ascii=False))
sources = ['include!("../../../crates/ruvue-backend-ruvis/src/emit/raw_input.rs");']
sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/toggle.rs");')
tests = ["joint", "toggle", "resources"]
effects = "--effects" in sys.argv
empty = "--empty" in sys.argv
if empty:
    sys.argv.remove("--empty")
    assert effects
    tests.append("empty")
for module in (["drag_empty"] if empty else ["drag_primary", "drag_required"] if effects else ["drag_primary"] if "--drag" in sys.argv else []):
    sources.append(f'include!("../../../crates/ruvue-backend-ruvis/src/emit/{module}.rs");')
if effects:
    sys.argv.remove("--effects")
    sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/drag_effects.rs");')
    tests.append("effects")
else:
    sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/drag_target.rs");')
if "--drag" in sys.argv:
    if not effects:
        sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/drag_bool.rs");')
    sys.argv.remove("--drag")
    sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/drag.rs");')
    native = "--source-modifiers" in sys.argv
    if native:
        assert effects
        sys.argv.remove("--source-modifiers")
        tests.append("source_modifiers")
    elif effects:
        sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/drag_end_effect.rs");')
    callbacks = "drag_native" if native else "drag_callbacks"
    sources.append(f'include!("../../../crates/ruvue-backend-ruvis/src/emit/{callbacks}.rs");')
    tests.append("drag")
if "--clipboard" in sys.argv:
    sys.argv.remove("--clipboard")
    sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/clipboard.rs");')
    tests.append("clipboard")
if "--selection" in sys.argv:
    sys.argv.remove("--selection")
    sources.append('include!("../../../crates/ruvue-backend-ruvis/src/emit/selection.rs");')
    tests.append("selection")
modules = [f'#[cfg(test)] #[path="../../../tools/events/{name}.rs"] mod {name};' for name in tests]
source = "\n".join(["use ruvis::ui::{self, Scene, Handle};",
               'include!("../../../crates/ruvue-backend-ruvis/src/emit/client_bounds.inc");', "use ruvue_runtime::events;",
               "use ruvue_runtime::app::WebValue as ListenerWebValue;",
               "pub mod input {", *sources, "}", *modules, ""])
# A shared target may reuse the last binary for packages of identical
# name/version even when the generated module lists differ.
variant = hashlib.sha256((manifest + source).encode()).hexdigest()[:16]
manifest = manifest.replace("{variant}", variant, 1)
# Cargo locks build artifacts, but does not protect generated sources.
target = root / "target"
target.mkdir(exist_ok=True)
env = os.environ.copy()
env.setdefault("CARGO_TARGET_DIR", str(target / "event-joint-cache"))
with tempfile.TemporaryDirectory(dir=target, prefix="event-joint-") as directory:
    out = Path(directory)
    (out / "src").mkdir()
    (out / "Cargo.toml").write_text(manifest, encoding="utf-8")
    (out / "src/lib.rs").write_text(source, encoding="utf-8")
    subprocess.run(["cargo", "test", *sys.argv[2:]], cwd=out, env=env, check=True)
