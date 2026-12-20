"""Replay the same logical coordinates across five script configurations."""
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
            for engine, suffix in [("native", "")] + [
                (e, s) for e in ("quickjs", "v8") for s in ("-ts", "-js")
            ]:
                entry = folder / f"Pointer{suffix}.rv"
                args = [cli, "test", entry, "--engine", engine, "--scenario", scenario,
                        "--scale", str(scale), "--json"]
                if renderer:
                    args.extend(["--ruvis-path", renderer])
                proc = subprocess.run(args, stdout=subprocess.PIPE)
                result = json.loads(proc.stdout)
                print(scale, engine, suffix, result.get("ok"), result.get("diagnostics"), flush=True)
                if proc.returncode or not result["ok"] or len(result["steps"]) != len(steps["steps"]):
                    raise RuntimeError(result)
                if engine == "native" and result["requiresVm"]:
                    raise RuntimeError("unexpected script VM")


if __name__ == "__main__":
    run(*sys.argv[1:])
