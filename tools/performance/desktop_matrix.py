"""Build and verify the eight desktop hosts before running them serially."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--library", type=Path, required=True, help="Component performance entry")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--build-only", action="store_true")
    args = parser.parse_args()
    if args.runs < 0:
        parser.error("Expected nonnegative warm run count")
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    env = dict(os.environ, RUVUE_DESKTOP_PROBE="1", RUVUE_OUTPUT_DIR=str(root / "hosts"))
    hosts = []
    for workload, entry in [("fluent", args.library.resolve()), ("base", HERE / "App.ruvue")]:
        for engine in ("quickjs", "v8"):
            for renderer in ("software", "gles"):
                name = f"{workload}-{engine}-{renderer}"
                started = time.perf_counter()
                proc = subprocess.run([args.cli.resolve(), "build", entry, "--json", "--engine",
                                       engine, "--renderer", renderer, "--release"],
                                      stdout=subprocess.PIPE, env=env, timeout=1800)
                elapsed = time.perf_counter() - started
                result = json.loads(proc.stdout)
                if proc.returncode or not result.get("ok") or not result.get("desktopProbe"):
                    raise RuntimeError(result.get("diagnostics", "Missing desktop probe"))
                exe = Path(result["executable"]).resolve()
                if result["engine"] != engine or result["requestedRenderer"] != renderer:
                    raise ValueError("Unexpected build configuration")
                flags = ["--binary", exe, "--renderer", renderer, "--engine", engine]
                subprocess.run([sys.executable, HERE / "audit_desktop.py", *flags,
                                "--out", root / f"audit-{name}.json"], check=True)
                metadata = dict(seconds=elapsed, cached=result["cached"], engine=engine,
                                renderer=renderer, workload=workload, cli=digest(args.cli),
                                entry=digest(entry), binary=digest(exe),
                                files={p.name: digest(p) for p in exe.parent.iterdir()
                                       if p.suffix.lower() in {".rs", ".toml", ".lock", ".dll", ".txt"}
                                       and p.name != "build.lock"})
                (root / f"build-{name}.json").write_text(json.dumps(metadata, indent=2), encoding="utf8")
                hosts.append((name, flags, metadata, exe))
    if args.build_only:
        return
    review = []
    for name, flags, metadata, exe in hosts:
        if digest(exe) != metadata["binary"]:
            raise ValueError("Executable changed after audit")
        report = root / f"result-{name}.json"
        subprocess.run([sys.executable, HERE / "desktop.py", *flags,
                        "--workload", metadata["workload"], "--runs", str(args.runs),
                        "--build-seconds", str(metadata["seconds"]), "--out", report], check=True)
        budgets = json.loads(report.read_bytes())["summary"]["budgets"]
        review.extend((name, key) for key, stats in budgets.items() if not stats["met"])
    if review:
        raise SystemExit(f"Latency budgets exceeded: {review}")


if __name__ == "__main__":
    main()
