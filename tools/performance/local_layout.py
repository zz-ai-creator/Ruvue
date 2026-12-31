"""Compare Release copies of local_layout.rs with the two native host manifests."""
import argparse
import os
from pathlib import Path
import statistics
import subprocess
from threading import Timer

import psutil

from runtime_profile import require, save, sha


def sample(host):
    with subprocess.Popen([host], env=dict(os.environ, RO_MEASURE_MEMORY="1"),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        watchdog = Timer(60, proc.kill)
        watchdog.start()
        try:
            process = psutil.Process(proc.pid)
            rows = [list(map(int, proc.stdout.readline().split())) for _ in range(20)]
            memory = process.memory_info()
            proc.stdin.close()
            require(proc.wait(timeout=10) == 0, host)
        finally:
            watchdog.cancel()
    require(all(len(row) == 7 and row[4] == 1 for row in rows), host)
    return dict(rows=rows, private=memory.private, peak=memory.peak_wset)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    hosts = dict(A=args.previous.resolve(), B=args.candidate.resolve())
    files = [*hosts.values(), Path(__file__), Path(__file__).with_suffix(".rs")]
    files.extend(p.with_name("icudtl.dat") for p in hosts.values())
    hashes = {str(p): sha(p) for p in files}
    require(sha(files[-1]) == sha(files[-2]) and sha(files[0]) != sha(files[1]), "bad pair")
    require(not args.report.exists(), args.report)
    data = dict(A=[], B=[])
    frames = None
    for k in "ABBABAAB":
        run = sample(hosts[k])
        current = [row[-1] for row in run["rows"]]
        require(len(set(current)) == 2 and frames in (None, current), "frame mismatch")
        frames = current
        data[k].append(run)
    for k, runs in data.items():
        print(k, [statistics.median(row[i] for run in runs for row in run["rows"]) for i in range(6)],
              [max(run[name] for run in runs) for name in ("private", "peak")])
    require(hashes == {str(p): sha(p) for p in files}, "changed inputs")
    save(args.report, dict(inputs=hashes, runs=data))


if __name__ == "__main__":
    main()
