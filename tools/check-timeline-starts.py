"""Interleave warm process launches for two prebuilt timeline desktop probes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
from statistics import median
import subprocess
import time
import psutil

report = runpy.run_path(str(Path(__file__).with_name("check-timeline-window.py")))["report"]


def launch(host, base):
    log = base.with_suffix(".jsonl")
    with log.open("xb") as out, base.with_suffix(".stderr").open("xb") as err:
        start = time.perf_counter()
        with subprocess.Popen([host, "--desktop-probe"], stdout=out, stderr=err,
                              env=dict(os.environ, RUVUE_TIMELINE_MOVES="3")) as child:
            try:
                process = psutil.Process(child.pid)
                first = None
                peak = 0
                while child.poll() is None:
                    now = time.perf_counter()
                    if now - start > 20:
                        raise TimeoutError(host)
                    if first is None and log.stat().st_size:
                        first = now - start
                    try:
                        mem = process.memory_info()
                        peak = max(peak, getattr(mem, "peak_wset", mem.rss))
                    except psutil.NoSuchProcess:
                        break
                    time.sleep(.002)
                assert child.wait(timeout=2) == 0 and first is not None
            finally:
                if child.poll() is None:
                    child.kill()
    result = report(log, 3)
    return dict(startMs=result["startMs"], observedMs=first*1000, peakBytes=peak,
                renderer=result["renderer"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("dev", type=Path)
    parser.add_argument("release", type=Path)
    parser.add_argument("--rounds", type=int, default=30)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    hosts = {"dev": args.dev.resolve(), "release": args.release.resolve()}
    data = {}
    for name, path in hosts.items():
        data[name] = dict(host=str(path), bytes=path.stat().st_size,
                          sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                          view=hashlib.sha256(path.with_suffix(".rvui").read_bytes()).hexdigest(),
                          samples=[])
    assert data["dev"]["sha256"] != data["release"]["sha256"]
    assert data["dev"]["view"] == data["release"]["view"]
    for i in range(args.rounds):
        for name in (list(hosts) if i % 2 == 0 else reversed(hosts)):
            record = launch(hosts[name], args.output / f"{name}-{i}")
            data[name]["samples"].append(record)
            (args.output / "summary.json").write_text(json.dumps(data, indent=2))
    for name, group in data.items():
        print(name, group["bytes"], {k: median(s[k] for s in group["samples"])
                                    for k in ("startMs", "observedMs", "peakBytes")})
