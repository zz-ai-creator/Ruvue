"""Run a generated native host, including a hidden child and vetoed exit."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def run(cli):
    entry = Path(__file__).with_name("WindowLifecycle.rv")
    result = subprocess.run([cli, "build", entry, "--engine", "native", "--json"],
                            capture_output=True)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace")[-2400:])
    with tempfile.TemporaryDirectory() as temp:
        trace = Path(temp) / "events"
        subprocess.run([json.loads(result.stdout)["executable"]], check=True, timeout=45,
                       env=dict(os.environ, RUVUE_LIFECYCLE_TRACE=str(trace)))
        events = trace.read_text(encoding="utf8").splitlines()
        expected = ["ready", "root", "hidden", "veto", "child-closed", "root-closed", "will", "quit"]
        if events != expected:
            raise RuntimeError(f"Unexpected native lifecycle {events!r}")
        print("Native lifecycle passed", events)


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
