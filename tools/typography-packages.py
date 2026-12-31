"""Exercise local, packaged and Git sources without using a remote registry."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

root = Path(__file__).resolve().parents[1]
fixture = root / "examples/typography"
work = root / "target/typography-packages" / str(time.time_ns())
lib = work / "kit"
cli = root / "target/debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")
print(work, flush=True)


def run(*args, cwd=lib, **env):
    p = subprocess.run(args, cwd=cwd, capture_output=True, timeout=300, env=dict(os.environ, **env))
    if p.returncode:
        raise RuntimeError((p.stderr + p.stdout)[-1500:])
    return p.stdout


shutil.copytree(fixture, lib / "src", ignore=shutil.ignore_patterns("App.rv", "One.rv", "*.json"))
(lib / "src/lib.rs").write_text("")
(lib / "Cargo.toml").write_text("""[workspace]
[package]
name="type-kit"
version="0.1.0"
edition="2024"
[package.metadata.ruvue]
[package.metadata.ruvue.components]
""" + "\n".join(f'{p.stem}="src/{p.name}"' for p in sorted((lib/"src").glob("*.rv"))) + """
[package.metadata.ruvue.styles]
"overrides.css"="src/overrides.css"
""")
run("git", "init", "-q")
run("git", "add", "src", "Cargo.toml")
run("git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
    "commit", "-qm", "Export typography presets")
run("cargo", "package", "--offline", "--target-dir", work / "artifacts")
unpacked = work / "artifacts/package/type-kit-0.1.0"
for mode, dep in (("path", f'path="{lib.as_posix()}"'),
                  ("package", f'path="{unpacked.as_posix()}"'), ("git", f'git="{lib.as_uri()}"')):
    app = work / mode
    (app / "src").mkdir(parents=True)
    (app / "src/lib.rs").write_text("")
    source = (fixture / "App.rv").read_text()
    names = re.findall(r"use crate::views::(\w+);", source)
    assert names
    source = source.replace("use crate::views::", "use kit::views::")
    source = source.replace("fn toggle", 'fn width(_state: &State)->String{"320px".into()}\nfn toggle')
    source = source.replace('<Caption2 ', '<Caption2 :style="{ width: width }" ')
    source += '<style scoped>.page :deep(.selected) { width: 400px !important; }</style>'
    checks=json.loads((fixture / "test.json").read_text())
    checks.insert(0, {"assertStyle":{"label":"Preview Caption2","width":320}})
    checks.insert(3, {"assertStyle":{"label":"Preview Caption2","width":400}})
    checks.append({"assertStyle":{"label":"Preview Caption2","width":320}})
    (app / "test.json").write_text(json.dumps(checks))
    (app / "src/App.rv").write_text(source.replace("./overrides.css", "kit/overrides.css"))
    (app / "Cargo.toml").write_text(f"""[workspace]
[package]
name="gallery"
version="0.1.0"
edition="2024"
[dependencies]
kit={{package="type-kit",{dep}}}
[package.metadata.ruvue]
entry="src/App.rv"
""")
    run("cargo", "metadata", "--format-version", "1", cwd=app, CARGO_NET_OFFLINE="false")
    for host in ("required", "off"):
        for engine in ("native",):
            env = dict(cwd=app, RUVUE_DEV_HOST=host, CARGO_NET_OFFLINE="true")
            tree = json.loads(run(cli, "tree", "--engine", engine, "--json", **env))
            assert [n["label"] for n in tree["elements"] if n["type"] == "text"] == names
            assert tree["execution"] == "rust-view"
            result = json.loads(run(cli, "test", "--scenario", app / "test.json",
                                    "--engine", engine, "--json", **env))
            assert result["ok"] and all(step["ok"] for step in result["steps"])
            (app / f"{host}-{engine}.json").write_text(json.dumps([tree, result], indent=2))
            print(mode, host, engine, "passed", flush=True)
