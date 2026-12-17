"""Exercise Cargo source propagation in a disposable application tree."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def run(base, *args, reject=None):
    result = subprocess.run(
        ["cargo", *args], cwd=base, text=True, encoding="utf-8", errors="replace",
        capture_output=True, env=dict(os.environ, RUVUE_CLI="unavailable", RUVIS_PATH="unavailable"),
    )
    if reject:
        if not result.returncode or reject not in result.stderr:
            raise RuntimeError(f"Expected rejection containing {reject}\n{result.stderr}")
    elif result.returncode or "unused dependency" in result.stderr:
        raise RuntimeError(result.stderr)
    return result.stdout


def generated(base):
    output = run(base, "build", "--locked", "-p", "sample-reader", "--message-format=json")
    reports = [json.loads(line) for line in output.splitlines()]
    matches = [r for r in reports if r["reason"] == "build-script-executed"
               and "sample-reader" in r["package_id"]]
    if len(matches) != 1:
        raise RuntimeError("Expected the application build script")
    return Path(matches[0]["out_dir"]) / "ruvue.rs"


def main():
    with tempfile.TemporaryDirectory(prefix="ruvue-native-") as tmp:
        base = Path(tmp) / "sources"
        shutil.copytree(ROOT / "examples/source-packages", base, ignore=shutil.ignore_patterns("target"))
        for file in base.glob("*/Cargo.toml"):
            text = file.read_text(encoding="utf-8")
            file.write_text(text.replace("../../../crates/", ROOT.as_posix() + "/crates/"), encoding="utf-8")
        leaf = base / "base/src/Caption.ruvue"
        app = base / "reader/src/App.ruvue"
        original = app.read_text(encoding="utf-8")
        asset = base / "base/assets/sample.txt"
        asset.parent.mkdir(exist_ok=True)
        asset.write_text("first", encoding="utf-8")
        output = generated(base)
        first = output.read_text(encoding="utf-8")
        if "Shared greeting" not in first or "sample-base@0.1.0/@assets/sample.txt" not in first:
            raise RuntimeError("Missing transitive source or asset")
        stamp = output.stat().st_mtime_ns
        if generated(base).stat().st_mtime_ns != stamp:
            raise RuntimeError("Unchanged output was rewritten")
        leaf.write_text("<template><text>Changed greeting</text></template>", encoding="utf-8")
        if "Changed greeting" not in generated(base).read_text(encoding="utf-8"):
            raise RuntimeError("Stale transitive source")
        asset.rename(asset.with_name("new.txt"))
        if "assets/new.txt" not in generated(base).read_text(encoding="utf-8"):
            raise RuntimeError("Stale transitive asset")
        for bad, error in [
            (original.replace("Greeting as Message", "Private as Message"), "does not export"),
            (original.replace("Greeting as Message", "Caption as Message").replace('"kit"', '"base"'), "No direct UI dependency"),
            ("<template><Window/></template>", "built-in <window>"),
        ]:
            app.write_text(bad, encoding="utf-8")
            run(base, "build", "--locked", "-p", "sample-reader", reject=error)
        app.write_text(original, encoding="utf-8")
        run(base, "test", "--locked", "--workspace")
        run(base, "run", "--locked", "-p", "sample-reader", "--", "--smoke")
        print("Cargo application, dependency boundaries, diagnostics, incremental inputs and smoke passed")


if __name__ == "__main__":
    main()
