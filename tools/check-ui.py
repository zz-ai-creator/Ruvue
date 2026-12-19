"""Verify UI-only checks against a real Rust application and a traced business crate."""
import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        work = Path(tmp)
        # At the same depth as examples/shipping, so relative path dependencies stay intact.
        shutil.copytree(ROOT / "examples/shipping", work, dirs_exist_ok=True,
                        ignore=shutil.ignore_patterns("target"))
        wrapper = work / ("trace.exe" if os.name == "nt" else "trace")
        source = work / "trace.rs"
        source.write_text(runpy.run_path(str(ROOT / "tools/check-rust-view.py"))["WRAPPER"])
        subprocess.run(["rustc", "--edition=2024", source, "-o", wrapper], check=True)
        log = work / "units.log"
        env = dict(os.environ, RUSTC_WRAPPER=str(wrapper), TRACE_FILE=str(log),
                   CARGO_TARGET_DIR=str(work / "target"))
        # Positive control. Fail if Cargo ignored the tracer.
        subprocess.run(["cargo", "build", "--locked", "-p", "rates"], cwd=work,
                       env=env, check=True)
        if "rates true false" not in log.read_text():
            raise RuntimeError("Missing rates compilation trace")
        log.write_bytes(b"")
        entry = work / "src/App.rv"
        original = entry.read_text(encoding="utf8")

        def check(*extra, success=True):
            proc = subprocess.run([cli, "check", "--ui", "--json", *extra], cwd=work,
                                  env=env, capture_output=True)
            result = json.loads(proc.stdout)
            if (proc.returncode == 0) != success or result["ok"] != success:
                raise RuntimeError(result)
            return result

        initial = check()
        guard = ("--expect-host", initial["hostFingerprint"])
        for old, new in [("Items", "Quantity"), ("12px", "16px")]:
            entry.write_text(original.replace(old, new), encoding="utf8")
            result = check(*guard)
            if result["viewFingerprint"] == initial["viewFingerprint"] or not result["hostMatches"]:
                raise RuntimeError(result)
        entry.write_text(original.replace("saturating_add(1)", "saturating_add(2)"), encoding="utf8")
        if check(*guard, success=False).get("hostMatches") is not False:
            raise RuntimeError("Rust change went undetected")
        entry.write_text(original, encoding="utf8")
        check(*guard)
        calls = log.read_text().splitlines()
        if any(not line.endswith(" true") for line in calls):
            raise RuntimeError(calls)
        print(json.dumps({"checks": 5, "compileUnits": 0, "links": 0, "targetProbes": len(calls)}))


if __name__ == "__main__":
    main()
