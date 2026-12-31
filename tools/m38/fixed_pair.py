"""Compare two immutable Release builds of Window.rv with windowing="fixed"."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import statistics
import subprocess
from threading import Timer

import psutil

from fixed_actions import fixed_actions


def run(host, n, verify):
    env = dict(os.environ, RUVUE_TEST_ROWS=str(n))
    for name in ("RUVUE_EXPERIMENTAL_WINDOW", "RUVUE_VIEW_WATCH", "RUVUE_TRACE"):
        env.pop(name, None)
    if verify:
        env["RUVUE_TRACE"] = "1"
    steps = fixed_actions(n)
    command = json.dumps(dict(command="measure", verifyFrames=verify))
    with subprocess.Popen([host, command], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf8") as proc:
        watchdog = Timer(180, proc.kill)
        watchdog.start()
        try:
            process = psutil.Process(proc.pid)
            info = json.loads(proc.stdout.readline())
            assert not info["debug"]
            print(json.dumps(steps), file=proc.stdin, flush=True)
            frames = json.loads(proc.stdout.readline())
            mem = process.memory_info()
            assert len(frames) == len(steps)
            clicks = [frames[2], *frames[8::2]]
            if verify:
                assert all(f["trace"]["sceneRowRoots"] == 10 for f in frames)
                for f in clicks:
                    t = f["trace"]["worker"]["native"]
                    assert t["rows"] == t["listDeltas"] == t["instanceVisits"] == 1
                    assert t["listSnapshots"] == 0
                    assert f["frame"]
                assert all(f["frame"] for f in frames)
                return dict(frames=[f["frame"] for f in frames],
                            collected=[f["trace"]["collected"] for f in clicks],
                            painted=[f["trace"]["painted"] for f in clicks],
                            encoded=[f["trace"]["worker"]["native"]["encodedBytes"] for f in clicks])
            return dict(ms=[f["ms"] for f in clicks], ready=info["readyMs"],
                        private=mem.private, peak=mem.peak_wset)
        finally:
            watchdog.cancel()
            proc.stdin.close()
            try:
                status = proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
                raise
            if status:
                raise RuntimeError((host, n, status))


def main():
    if not __debug__:
        raise RuntimeError("Assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    hosts = dict(A=args.previous.resolve(), B=args.candidate.resolve())
    files = [*hosts.values(), *(p.with_name("icudtl.dat") for p in hosts.values())]

    here = Path(__file__).resolve().parent
    files.extend(here / name for name in ("fixed_pair.py", "fixed_actions.py", "Window.rv", "CounterRow.rv"))

    def hashes():
        return {str(p): sha256(p.read_bytes()).hexdigest() for p in files}

    initial = hashes()
    assert initial[str(files[0])] != initial[str(files[1])]
    assert initial[str(files[2])] == initial[str(files[3])]
    report = dict(hashes=initial)
    for n in (10000, 100000):
        rows = {k: dict(samples=[], trace=run(host, n, True)) for k, host in hosts.items()}
        assert rows["A"]["trace"]["frames"] == rows["B"]["trace"]["frames"]
        for key in "ABBABAAB":
            rows[key]["samples"].append(run(hosts[key], n, False))
        for key, group in rows.items():
            group["medianMs"] = statistics.median(t for s in group["samples"] for t in s["ms"])
            print(n, key, group["medianMs"])
        report[n] = rows
    assert hashes() == initial
    with args.report.open("x", encoding="utf8") as file:
        json.dump(report, file, indent=2)


if __name__ == "__main__":
    main()
