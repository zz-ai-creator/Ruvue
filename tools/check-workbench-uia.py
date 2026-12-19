"""Exercise the workbench via Windows UI Automation in its own desktop processes."""
import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def build(cli, out, renderer):
    ws = shutil.copytree(ROOT / "examples/rust-workbench", out / "workspace",
                         ignore=shutil.ignore_patterns("target", "ruvue-generated"))
    for manifest in ws.glob("*/Cargo.toml"):
        manifest.write_text(manifest.read_text().replace("../../../crates/", (ROOT/"crates").as_posix()+"/"))
    subprocess.run([cli, "prepare"], cwd=ws/"kit", check=True)
    entry = ws / "desk/src/App.rv"
    original = entry.read_text()
    parent = runpy.run_path(str(ROOT / "tools/check-rust-workbench.py"))["SCRIPT"]
    for lang, vm in [("rust", "native"), ("ts", "quickjs"), ("js", "quickjs"), ("ts", "v8"), ("js", "v8")]:
        if lang != "rust":
            script = parent if lang == "ts" else parent.replace('"ts"', '"js"').replace(": string", "")
            entry.write_text(original.split("<script")[0] + script + original.split("</script>")[1])
        folder = out / f"{lang}-{vm}"
        folder.mkdir()
        shutil.copy2(entry, folder / "App.rv")
        cmd = [cli, "build", "--engine", vm, "--json"]
        if renderer:
            cmd.extend(["--ruvis-path", renderer])
        p = subprocess.run(cmd, cwd=ws/"desk", env=dict(os.environ, RUVUE_OUTPUT_DIR=str(folder)),
                           capture_output=True, timeout=900)
        (folder/"build.json").write_bytes(p.stdout)
        (folder/"build.log").write_bytes(p.stderr)
        p.check_returncode()
        data = json.loads(p.stdout)
        assert data["engine"] == vm and data["requiresVm"] == (vm != "native")
        yield folder, Path(data["executable"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--ruvis-path", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    failed = []
    for folder, binary in build(args.cli.resolve(), out, args.ruvis_path.resolve() if args.ruvis_path else None):
        result = subprocess.run(["pwsh", "-NoProfile", "-File", ROOT/"tools/check-workbench-uia.ps1",
                                 "-Binary", binary], capture_output=True, timeout=120)
        (folder/"uia.json").write_bytes(result.stdout)
        (folder/"uia.log").write_bytes(result.stderr)
        report = json.loads(result.stdout)
        if result.returncode or report["issues"]:
            failed.append(folder.name)
        print(folder.name, len(report["trace"]), report["issues"], flush=True)
    if failed:
        raise SystemExit(f"UI Automation failed: {failed}")
