"""Observe ancestor-only clipping, full occlusion and restoration at three scales."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

folder = Path(__file__).resolve().parent


def scenario(scale):
    def clip(count, height):
        width = 200 if height else 0
        shown = "true" if height else "false"
        return {"assertVisible": f"{count} {shown} 0 0 {int(width*scale)} {int(height*scale)}"}

    def scroll(delta):
        return {"wheel": {"at": [20, 30], "deltaY": delta}}

    return {"version": 1, "steps": [
        clip(1, 80), scroll(80), clip(2, 60), scroll(120), clip(3, 0),
        scroll(40), clip(3, 0), scroll(-200), clip(4, 80),
    ]}


with tempfile.TemporaryDirectory(dir="target") as tmp:
    path = Path(tmp) / "clip.json"
    for suffix, engine in [("", "native"), *[
        (ext, vm) for ext in ("-ts", "-js") for vm in ("quickjs", "v8")
    ]]:
        for scale in (1, 1.25, 2):
            data = scenario(scale)
            path.write_text(json.dumps(data))
            cmd = [sys.argv[1], "test", folder / f"Clip{suffix}.rv", "--engine", engine,
                   "--scenario", path, "--scale", str(scale), "--json"]
            if len(sys.argv) > 2 and sys.argv[2] != "crates.io":
                cmd.extend(["--ruvis-path", sys.argv[2]])
            result = subprocess.run(cmd, stdout=subprocess.PIPE)
            report = json.loads(result.stdout)
            print(suffix, engine, scale, report.get("ok"), report.get("diagnostics"), flush=True)
            if result.returncode or not report["ok"] or len(report["steps"]) != len(data["steps"]):
                raise RuntimeError(report)
