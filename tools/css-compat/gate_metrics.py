"""Wall times and optional rustc evidence for the serial CSS gates."""
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]


def rust_trace(folder):
    if os.getenv("RUSTC_WRAPPER"):
        raise RuntimeError("Rust tracing requires an unset RUSTC_WRAPPER")
    folder = folder.resolve()
    wrapper = folder / ("trace.exe" if os.name == "nt" else "trace")
    rs = folder / "trace.rs"
    rs.write_text(runpy.run_path(str(ROOT / "tools/check-rust-view.py"))["WRAPPER"], encoding="utf8")
    subprocess.run(["rustc", "--edition=2024", rs, "-o", wrapper], check=True)
    units = folder / "units.log"
    units.write_bytes(b"")
    env = dict(os.environ, RUSTC_WRAPPER=str(wrapper), TRACE_FILE=str(units))
    subprocess.run([wrapper, "rustc", "--crate-name", "trace_probe", "--edition=2024", rs,
                    "--emit=metadata", "--out-dir", folder], env=env, check=True)
    if units.read_text().splitlines() != ["trace_probe false false"]:
        raise RuntimeError("Invalid rustc trace")
    return env, units


def counts(path):
    units = links = app_links = 0
    for line in path.read_text(encoding="utf8").splitlines():
        name, link, probe = line.split()
        if link not in ("true", "false") or probe not in ("true", "false"):
            raise ValueError(f"Malformed rustc trace: {line}")
        if probe == "false":
            units += 1
            if link == "true":
                links += 1
                if re.fullmatch(r"ruvue_[0-9a-f]{32}", name):
                    app_links += 1
    return dict(units=units, linkRequests=links, appLinkRequests=app_links)


def run_gate(out, label, command, registry, environment, trace):
    env = environment.copy()
    if registry:
        env.pop("RUVIS_PATH", None)
    log = out / (label + ".log")
    hosts = out / (label + ".hosts.jsonl")
    hosts.write_bytes(b"")
    env["RUVUE_CSS_HOST_LOG"] = str(hosts.resolve())
    units = out / (label + ".rustc")
    if trace:
        units.write_bytes(b"")
        env["TRACE_FILE"] = str(units.resolve())
    print("Running", label, flush=True)
    start = time.monotonic()
    code = None
    try:
        with log.open("wb") as stream:
            code = subprocess.run(command, cwd=ROOT, env=env, stdout=stream,
                                  stderr=subprocess.STDOUT).returncode
    finally:
        seconds = time.monotonic() - start
        row = dict(label=label, seconds=seconds, returncode=code,
                   rustc=counts(units) if trace else None)
        with (out / "timings.jsonl").open("a", encoding="utf8") as stream:
            print(json.dumps(row), file=stream)
    if code:
        raise SystemExit(f"{label} failed ({code}), see {log}")
    return row
