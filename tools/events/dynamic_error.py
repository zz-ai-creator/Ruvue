"""Verify a failed listener switch points to the original UTF-8 attribute."""
import argparse
import json
import os
from pathlib import Path
import subprocess

from matrix import ROOT, OUT, HERE, hosts

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("ruvis", type=Path)
args = parser.parse_args()
out = OUT / "invalid-name"
out.mkdir(parents=True, exist_ok=True)
for entry, engine, mode, flags in hosts("DynamicOn"):
    source = (HERE / f"{entry}.rv").read_text(encoding="utf8")
    source = source.replace("pointerdown", "invalidname").replace(
        "<template>", "<template>\n  <!-- \u6d4b\u8bd5 -->"
    ).encode()
    byte = source.index(b"v-on:[name]" if engine == "native" else b"@[name]")
    path = out / f"{entry}.rv"
    path.write_bytes(source)
    env = os.environ.copy()
    env.pop("RUVUE_DEV_HOST", None)
    if engine != "native":
        env["RUVUE_DEV_HOST"] = "required" if mode == "shared" else "off"
    run = subprocess.run(
        [args.cli.resolve(), "test", path, "--scenario", HERE / "dynamicon.json",
         "--ruvis-path", args.ruvis.resolve(), "--json", *flags],
        cwd=ROOT, env=env, stdout=subprocess.PIPE,
    )
    (out / f"{entry}-{engine}-{mode}.json").write_bytes(run.stdout)
    result = json.loads(run.stdout)
    assert run.returncode != 0 and not result["ok"], result
    assert (result["engine"], result["execution"]) == (engine, mode), result
    [diagnostic] = result["diagnostics"]
    assert diagnostic["step"] == 11, diagnostic
    assert diagnostic["message"].endswith(f"Unknown dynamic event invalidname at byte {byte}"), diagnostic
    print(entry, engine, mode, byte, flush=True)
