"""Freeze native and mixed benchmark executables with matched views and renderer features."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import time


ROOT = Path(__file__).resolve().parents[1]


def build(cli, out, renderer):
    workspace = out / "workbench"
    if not workspace.exists():
        shutil.copytree(ROOT / "examples/rust-workbench", workspace,
                        ignore=shutil.ignore_patterns("target", "ruvue-generated"))
        for manifest in workspace.glob("*/Cargo.toml"):
            manifest.write_text(manifest.read_text().replace("../../../crates/", (ROOT / "crates").as_posix() + "/"),
                                encoding="utf-8")
    subprocess.run([cli, "prepare"], cwd=workspace / "kit", check=True)
    app = workspace / "timeline"
    initial = (ROOT / "examples/rust-workbench/timeline/src/App.rv").read_text()
    template, tail = initial.split('<script lang="rust">')
    style = tail.split("</script>")[1]
    source = app / "src/App.rv"
    cases = [("rust", "native"), ("ts", "quickjs"), ("js", "quickjs"), ("ts", "v8"), ("js", "v8")]
    for release in (False, True):
        for lang, engine in cases:
            case = f"{lang}-{engine}-" + ("release" if release else "dev")
            folder = out / case
            folder.mkdir(exist_ok=True)
            if (folder / "meta.json").exists():
                previous = json.loads((folder / "meta.json").read_bytes())
                if previous.get("requestedRenderer") != renderer:
                    raise ValueError(f"Cached renderer differs in {folder}")
                continue
            print("Building", case, flush=True)
            source.write_text(initial if lang == "rust" else template + f"""<script setup lang="{lang}">
import {{ Timeline }} from "kit";
const shown = ref(true);
function toggle() {{ shown.value = !shown.value; }}
</script>""" + style, encoding="utf-8")
            env = dict(os.environ, RUVUE_DESKTOP_PROBE="timeline", RUVUE_OUTPUT_DIR=str(folder))
            cmd = [cli, "build", "--engine", engine, "--renderer", renderer, "--json"]
            start = time.perf_counter()
            result = subprocess.run(cmd + (["--release"] if release else []), cwd=app,
                                    capture_output=True, env=env, timeout=1800)
            (folder / "build.json").write_bytes(result.stdout)
            (folder / "build.log").write_bytes(result.stderr)
            assert result.returncode == 0, (case, result.stdout[-900:], result.stderr[-500:])
            data = json.loads(result.stdout)
            assert data["requestedRenderer"] == renderer
            assert data["desktopProbe"] and data["requiresVm"] == (lang != "rust")
            exe = Path(data["executable"])
            assert folder in exe.parents
            def digest(path):
                return sha256(path.read_bytes()).hexdigest()
            metadata = dict(exe=str(exe), cli=digest(cli), engine=engine, release=release,
                            requestedRenderer=renderer, binary=digest(exe), view=digest(Path(data["view"])),
                            bytes=exe.stat().st_size, buildSeconds=time.perf_counter()-start)
            shutil.copy2(source, folder / "App.rv")
            (folder / "meta.json").write_text(json.dumps(metadata, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--renderer", choices=["software", "gpu"], default="software")
    options = parser.parse_args()
    build(options.cli.resolve(), options.output.resolve(), options.renderer)
