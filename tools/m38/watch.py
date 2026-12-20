"""Windows real run --watch. Only modify a temporary copy and close our own host."""
import json
import os
from pathlib import Path
import psutil
import runpy
import subprocess
import sys
import tempfile
import time

here = Path(__file__).resolve().parent
folder = Path(tempfile.mkdtemp(dir="target", prefix="watch-fixed-")).resolve()
entry = folder / "Window.rv"
source = (here / entry.name).read_text(encoding="utf8")
entry.write_text(source, encoding="utf8")
(folder / "CounterRow.rv").write_bytes((here / "CounterRow.rv").read_bytes())
log = folder / "watch.log"
print(log, flush=True)
env = dict(os.environ, RUVUE_FRAME_TRACE="1", RUVUE_TEST_ROWS="100")
env.pop("RUVUE_EXPERIMENTAL_WINDOW", None)

def observe(expected, start, timeout):
    limit = time.monotonic()+timeout
    while time.monotonic()<limit:
        assert cli.poll() is None, log
        records = log.read_bytes()[start:].splitlines()
        for line in reversed(records):
            if line.startswith(b'{"cache"') and line.endswith(b"}"):
                sample = json.loads(line)
                if sample["mounted"] == expected:
                    return sample["frame"]
                break
        time.sleep(.05)
    raise TimeoutError((expected, log))

def children():
    return [child for child in psutil.Process(cli.pid).children() if child.name()=="app.exe"]

with log.open("wb") as out, subprocess.Popen([sys.argv[1],"run",entry,"--watch","--engine","native",*sys.argv[2:]],
                                            env=env, stdout=out, stderr=out) as cli:
    host = None
    try:
        frame = observe(302,0,180)
        host, = children()
        win = runpy.run_path(str(here.parent / "m40/scroll.py"))
        hwnd = win["locate"](host.pid)
        assert hwnd
        exe = Path(host.exe())
        modified = exe.stat().st_mtime_ns
        for mode, count in [("fixed",32),("none",302),("fixed",32)]:
            start = log.stat().st_size
            entry.write_text(source.replace('id="results"', f'id="results" windowing="{mode}"'), encoding="utf8")
            current = observe(count,start,15)
            assert children()==[host] and modified==exe.stat().st_mtime_ns and current>frame
            print(host.pid, mode, count, current, flush=True)
            assert win["locate"](host.pid) == hwnd
            frame = current
        assert win["u"].PostMessageW(hwnd,16,0,0)
        assert host.wait(3) in (0, None)
        assert cli.wait(5) == 0
    finally:
        if cli.poll() is None:
            for child in children():
                child.terminate()
            try:
                cli.wait(5)
            except subprocess.TimeoutExpired:
                cli.terminate()
