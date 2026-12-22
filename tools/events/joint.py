"""Exercise the real renderer without changing the workspace lock."""
import json
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
renderer = Path(sys.argv[1]).resolve() / "crates/ruvis"
out = root / "target/e1-joint"
(out / "src").mkdir(parents=True, exist_ok=True)
(out / "Cargo.toml").write_text("""[workspace]
[package]
name="e1-joint"
version="0.0.0"
edition="2024"
[dependencies]
ruvue-runtime={path="../../crates/ruvue-runtime"}
ruvis={%s,default-features=false,features=["ui"]}
[dev-dependencies]
ruvue-compiler={path="../../crates/ruvue-compiler"}
""" % ('version="=0.2.6"' if sys.argv[1] == "crates.io" else "path=" + json.dumps(renderer.as_posix(), ensure_ascii=False)), encoding="utf-8")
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
    emit = root / "crates/ruvue-backend-ruvis/src/emit"
    source = (emit / (callbacks + ".rs")).read_text(encoding="utf8")
    if native:
        assert source.count("// @drag_move_hook") == 1
        source = source.replace("// @drag_move_hook", (emit / "drag_move.inc").read_text(encoding="utf8"))
    sources.append(source)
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
(out / "src/lib.rs").write_text(
    "\n".join(["use ruvis::ui::{self, Scene, Handle};", "use ruvue_runtime::events;",
               'include!("../../../crates/ruvue-backend-ruvis/src/emit/client_bounds.inc");',
               "pub mod input {", *sources, "}", *modules, ""]), encoding="utf-8"
)
subprocess.run(["cargo", "test", *sys.argv[2:]], cwd=out, check=True)
