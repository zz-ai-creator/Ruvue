"""Replay the same logical coordinates across native development and release hosts."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def run(cli, renderer=None):
    folder = Path(__file__).resolve().parent
    steps = json.loads((folder / "pointer.json").read_bytes())
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        scenario = Path(tmp) / "steps.json"
        for scale in (1, 1.25, 2):
            # The platform reports whole physical pixels, including fractional DPI.
            for event, index, label in [("doubleClick", 0, "Open"), ("contextMenu", 2, "Menu")]:
                x, y = steps["steps"][index][event]
                factor = 1.0 / scale
                actual = [float(int(int(c * scale + .5) * factor)) for c in (x, y)]
                coords = " ".join(str(int(v)) if v.is_integer() else str(v) for v in actual)
                steps["steps"][index + 1]["assertVisible"] = f"{label} {coords}"
            scenario.write_text(json.dumps(steps))
            for flags in ([], ["--release"]):
                entry = folder / "Pointer.rv"
                args = [cli, "test", entry, *flags, "--scenario", scenario,
                        "--scale", str(scale), "--json"]
                if renderer:
                    args.extend(["--ruvis-path", renderer])
                proc = subprocess.run(args, stdout=subprocess.PIPE)
                result = json.loads(proc.stdout)
                print(scale, flags, result.get("ok"), result.get("diagnostics"), flush=True)
                if proc.returncode or not result["ok"] or len(result["steps"]) != len(steps["steps"]):
                    raise RuntimeError(result)
                if result["engine"] != "native" or result["requiresVm"]:
                    raise RuntimeError("unexpected script VM")


if __name__ == "__main__":
    run(*sys.argv[1:])
