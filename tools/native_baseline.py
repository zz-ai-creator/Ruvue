"""Run the native baseline from the repository root. Each run has its own output."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

from ci_evidence import ROOT, preflight, require
from ruvis_snapshot import LOCAL, source_revision

B = "9b597df34cfee8e9b2cadecaae17c74a1c28dc78"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sources():
    files = subprocess.check_output(["git","ls-files","-z","--cached","--others","--exclude-standard",
                                     "--","apps","crates","tools","examples","Cargo.toml","Cargo.lock",".cargo"])
    h = hashlib.sha256()
    for name in sorted(files.split(b"\0")):
        if name:
            h.update(name + b"\0")
            h.update(bytes.fromhex(digest(Path(os.fsdecode(name)))))
    return h.hexdigest()


def fingerprint():
    return dict(inputs=sources(), revision=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
                renderer=source_revision(LOCAL), lock=digest(ROOT / "Cargo.lock"),
                compiler=subprocess.check_output(["rustc", "-vV"], text=True).strip(),
                platform=platform.platform())


ENTRY = "examples/rust-counter/Counter.rv"
SCENARIO = "examples/rust-counter/test.json"
PINS = {
    ENTRY: "c851b08cb4b2854686a98d2a35da9f456518ab2315d784b96207330b828577f0",
    SCENARIO: "13eacc2fc44e3af5a3d4596a70a6d49f84df3b083d583bbd9162426c3247cc69",
    "Cargo.lock": "14b7df17fe820a959312e311a2fba9b06e7e3f5db99313a6b597773a7da19626",
}
B_RENDERER = "sha256:9dbb86418457c832fefd6d32d86757d010a08ef30c89bd5b039642ba3d7bde32"


def check_build(cold, warm):
    expected = [next(iter(step)) for step in json.loads((ROOT / SCENARIO).read_bytes())]
    for data in (cold, warm):
        require(data["ok"] and data["engine"] == "native" and data["requiresVm"] is False
                and data["behavior"] == "rust" and data["execution"] == "static-rust"
                and data["hostCache"]["profile"] == "release"
                and data["hostCache"]["renderer"] == "software", "Wrong native workload")
        require(Path(data["entry"]).as_posix() == ENTRY, "Counter entry changed")
        require([s["action"] for s in data["steps"]] == expected
                and all(s["ok"] is True for s in data["steps"]), "Counter steps changed")
    require(not cold["cached"] and cold["rebuilt"] and not cold["hostCache"]["cargoFresh"],
            "Expected an empty host cache")
    require(warm["cached"] and not warm["rebuilt"] and warm["hostCache"]["cargoFresh"],
            "Unexpected warm build")
    require(cold["hostCache"]["key"] == warm["hostCache"]["key"]
            and cold["executable"] == warm["executable"], "Host changed")


def counter(cli, folder):
    env = dict(os.environ, RUVUE_CACHE_DIR=str(folder / "cache"))
    require(not Path(env["RUVUE_CACHE_DIR"]).exists(), "Use an empty directory")
    runs = []
    for label in ("cold", "warm"):
        start = time.perf_counter()
        raw = subprocess.check_output([cli, "test", "examples/rust-counter/Counter.rv", "--release",
            "--scenario", "examples/rust-counter/test.json", "--engine", "native", "--json"], env=env)
        elapsed = time.perf_counter() - start
        (folder / f"{label}.json").write_bytes(raw)
        data = json.loads(raw)
        exe = Path(data["executable"])
        runs.append(dict(seconds=elapsed, binary=digest(exe), size=exe.stat().st_size,
                         artifacts=len(data["rebuilt"])))
    check_build(*(json.loads((folder / f"{k}.json").read_bytes()) for k in ("cold", "warm")))
    require(runs[0]["binary"] == runs[1]["binary"], "Cache changed the executable")
    return runs


def watch(binary, folder):
    for i in range(5):
        raw = subprocess.check_output([binary])
        rows = list(map(json.loads, raw.splitlines()))
        require([row["case"] for row in rows] == ["noop","css","template","rust","recover"] * 7,
                "Incomplete watch matrix")
        (folder / f"watch-{i}.jsonl").write_bytes(raw)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--probes", action="store_true", help="Also measure state and watch in Release")
    args = parser.parse_args()
    os.chdir(ROOT)
    out = args.out.resolve()
    require(out.is_relative_to(ROOT / "target"), "Use a new folder under target")
    out.mkdir(parents=True, exist_ok=False)
    os.environ.update(RUVIS_PATH=str(LOCAL), RUVUE_DEV_ROOT=str(ROOT), RUVUE_CACHE_DIR=str(out / "offline-cache"))
    preflight()
    start = fingerprint()
    # source_revision already verifies the candidate against its own pinned
    # manifest. Keep the historical identity separate in the measurement.
    if start["revision"] == B:
        require(start["renderer"] == B_RENDERER, "Renderer differs from B")
    for name, pin in PINS.items():
        require(hashlib.sha256((ROOT / name).read_text(encoding="utf8").encode()).hexdigest() == pin,
                f"B input changed: {name}")
    subprocess.run(["cargo","build","--locked","-p","ruvue-cli"],check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR","target")).resolve()
    suffix = ".exe" if os.name == "nt" else ""
    cli = target / "debug" / ("ruvue"+suffix)
    summary = dict(reference=B, referenceRenderer=B_RENDERER, pins=PINS, source=start, cli=digest(cli), counter=counter(cli, out))
    subprocess.run([sys.executable,"tools/web-seal.py","--core","--cli",cli], check=True)
    subprocess.run([sys.executable,"tools/offline-shell.py",cli,"--out",out,"--count","1000"], check=True)
    replay = json.loads((out/"rust/report.json").read_bytes())
    require(replay["status"]=="measured" and replay["renderer"]==start["renderer"]
            and replay["git"]==start["revision"] and replay["cli"]==summary["cli"], "Replay mismatch")
    if args.probes:
        subprocess.run(["cargo","build","--locked","--release","-p","ruvue-backend-ruvis",
                        "--example","native_watch"],check=True)
        watch(target / "release/examples" / ("native_watch"+suffix), out)
        subprocess.run([sys.executable,"tools/performance/native_dispatch.py",out/"cold.json",out/"dispatch"],check=True)
    require(start==fingerprint() and digest(cli)==summary["cli"], "Build inputs changed")
    (out/"baseline.json").write_text(json.dumps(summary,indent=2),encoding="utf8")


if __name__ == "__main__":
    main()
