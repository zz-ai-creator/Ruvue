"""Replay the Counter release controls produced by host-size.py."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--cli", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    out = args.directory.resolve()
    report = json.loads((out / "report.json").read_text(encoding="utf8"))
    groups = report["groups"]
    assert len(groups) == 7
    view = json.loads(subprocess.check_output(
        [args.cli.resolve(), "emit", "examples/counter/Rust.rv", "--json"], cwd=root))["view"]
    view["mode"] = "inspect"
    baseline = None
    for name, data in groups.items():
        folder = out / name
        exe = folder / "app.exe"
        family = name.split("-")[0]
        assert data["source"] == groups[family + "-full"]["source"]
        assert hashlib.sha256(exe.read_bytes()).hexdigest() == data["sha256"]
        if family == "desktop":
            assert (folder / "app.rvui").read_bytes() == (out / "desktop-full/app.rvui").read_bytes()
            subprocess.run(["pwsh", "-NoProfile", "-File", root / "tools/host-size-window.ps1",
                            "-Directory", folder], check=True)
            continue
        image = folder / "frame.png"
        image.unlink(missing_ok=True)
        for command in ("test", "render"):
            options = dict(command=command, scenario=str(root / "examples/counter/smoke.json"), output=str(image))
            result = subprocess.run([exe, json.dumps(options)], input=json.dumps(view).encode(),
                                    env=dict(os.environ, RUVUE_VIEW_STDIN="1"), capture_output=True, timeout=30)
            (folder / (command + ".log")).write_bytes(result.stdout + result.stderr)
            if command == "render" and name == "ui-no-png":
                assert result.returncode and b"Cannot save" in result.stderr and b"Image" in result.stderr
                assert not image.exists()
                continue
            result.check_returncode()
            if command == "test":
                steps = json.loads(result.stdout)["steps"]
                assert len(steps) == 7 and all(step["ok"] for step in steps)
            else:
                if baseline is None:
                    baseline = image.read_bytes()
                assert image.read_bytes() == baseline
        print(name, "passed")


if __name__ == "__main__":
    main()
