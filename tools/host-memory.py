"""Sample the native preview child during repeated resource remounts. Requires psutil."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import psutil

cli = Path(sys.argv[1]).resolve()
root = Path(__file__).resolve().parents[1] / "examples/host-api"
steps = json.loads((root / "resources.json").read_text(encoding="utf-8"))
with tempfile.TemporaryDirectory() as tmp:
    scenario = Path(tmp) / "scenario.json"
    output = Path(tmp) / "report.json"
    for cycles in (10, 100):
        samples = []
        scenario.write_text(json.dumps(steps * cycles), encoding="utf-8")
        with output.open("wb") as stdout:
            command = [cli, "test", root / "Resources.rv", "--engine", "native",
                       "--scenario", scenario, "--json"]
            with subprocess.Popen(command, stdout=stdout) as child:
                process = psutil.Process(child.pid)
                while child.poll() is None:
                    try:
                        for app in process.children():
                            if app.name().lower() in ("app", "app.exe"):
                                samples.append(app.memory_info().rss)
                    except psutil.NoSuchProcess:
                        pass
                    time.sleep(0.025)
        result = json.loads(output.read_bytes())
        assert child.returncode == 0 and result["ok"], result.get("diagnostics")
        assert len(result["steps"]) == len(steps) * cycles
        assert samples, "No native preview sampled"
        print(cycles, "cycles", len(samples), "samples", max(samples), "peak sampled RSS bytes")
