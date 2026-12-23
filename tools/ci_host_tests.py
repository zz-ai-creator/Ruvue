"""Compile CLI test harnesses once. Each isolated consumer still runs its full ignored suite."""
import json
from pathlib import Path
import shutil
import subprocess
import time

from ci_fingerprint import OUT, ROOT, digest, require

PACK = OUT / "host-tests"
CLI = OUT / "debug/ruvue.exe"


def targets(groups, group):
    return (["ruvue"] if group == "hosts" else []) + list(groups[group])


def build(groups):
    start = time.monotonic()
    command = ["cargo", "test", "--locked", "--config", "profile.dev.debug=0",
               "-p", "ruvue-cli", "--no-run", "--message-format=json-render-diagnostics"]
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, check=True)
    harnesses = {}
    compiled = links = 0
    for line in result.stdout.splitlines():
        message = json.loads(line)
        if message["reason"] != "compiler-artifact":
            continue
        exe = message.get("executable")
        if not message["fresh"]:
            compiled += 1
            links += int(bool(exe))
        if not exe or not message["profile"]["test"]:
            continue
        name = message["target"]["name"]
        require(name not in harnesses, "Duplicate CLI test binary")
        harnesses[name] = Path(exe)
    expected = [t for g in groups for t in targets(groups, g)]
    require(sorted(harnesses) == sorted(expected), "Changed Cargo test target inventory")
    PACK.mkdir()
    # env!("CARGO_BIN_EXE_ruvue") points to the original target/debug location.
    hashes = {}
    for name, path in dict(harnesses, application=CLI).items():
        dest = PACK / (name + ".exe")
        shutil.copyfile(path, dest)
        hashes[name] = digest(dest.read_bytes())
    return dict(root=str(ROOT), hashes=hashes, seconds=time.monotonic()-start,
                compiled=compiled, links=links, command=command)


def validate(groups, group, proof, row):
    if row.get("hostBuild") == "cargo":
        require(not row.get("testCommands") and row["command"][:2] == ["cargo", "test"]
                and row.get("compiled", 0) + row.get("fresh", 0) > 0, "Missing local Cargo evidence")
        return
    names = targets(groups, group)
    require(proof and row.get("testCommands") ==
            [[str(PACK / (k + ".exe")), "--ignored", "--test-threads=1"] for k in names]
            and row.get("binaryHashes") == {k: proof["hashes"][k] for k in names + ["application"]},
            "Wrong CLI harness selection or digest")


def run(groups, group, proof, row):
    require(proof["root"] == str(ROOT), "Test harness checkout changed")
    names = targets(groups, group)
    paths = {k: PACK / (k + ".exe") for k in names + ["application"]}
    def verify():
        for name, path in paths.items():
            require(digest(path.read_bytes()) == proof["hashes"][name], "Invalid test binary " + name)
    verify()
    row["binaryHashes"] = {k: digest(p.read_bytes()) for k, p in paths.items()}
    CLI.parent.mkdir(exist_ok=True)
    shutil.copyfile(paths["application"], CLI)
    row.update(cargoProfile="test", compiled=0, fresh=0, link_targets=0, tests=[], testCommands=[])
    for name in names:
        command = [str(paths[name]), "--ignored", "--test-threads=1"]
        row["testCommands"].append(command)
        result = subprocess.run(command, cwd=ROOT / "apps/cli", stdout=subprocess.PIPE,
                                text=True, encoding="utf8", errors="replace")
        print(result.stdout, flush=True)
        if result.returncode:
            raise RuntimeError(f"{name} failed with exit {result.returncode}")
        row["tests"].extend(s.strip() for s in result.stdout.splitlines()
                            if s.startswith("test ") and " ... " in s)
    verify()
    require(digest(CLI.read_bytes()) == proof["hashes"]["application"], "CLI changed during host tests")
    return {}

