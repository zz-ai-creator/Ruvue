"""Measure interleaved timeline launches, idle memory and sustained drag."""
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

probe = runpy.run_path(str(Path(__file__).with_name("check-timeline-window.py")))


def measure(host, base, moves, idle):
    log = base.with_suffix(".jsonl")
    errors = base.with_suffix(".stderr")
    env = dict(os.environ, RUVUE_TIMELINE_MOVES=str(moves), RUVUE_TIMELINE_IDLE=str(int(idle)),
               RUVUE_VM_AUDIT="1")
    with log.open("xb") as out, errors.open("xb") as err:
        start = time.perf_counter()
        with subprocess.Popen([host, "--desktop-probe"], stdout=out, stderr=err, env=env) as child:
            try:
                process = psutil.Process(child.pid)
                observed, peak = None, 0
                quiet = []
                while child.poll() is None:
                    now = time.perf_counter()
                    if now - start > 20 + moves / 4:
                        raise TimeoutError(host)
                    if observed is None and log.stat().st_size:
                        observed = now
                    try:
                        info = process.memory_info()
                    except psutil.NoSuchProcess:
                        break
                    peak = max(peak, getattr(info, "peak_wset", info.rss))
                    if idle and observed and .4 <= now - observed <= .85:
                        quiet.append(info.rss)
                    time.sleep(.01 if idle else .002)
                assert child.wait(timeout=2) == 0 and observed is not None, errors
            finally:
                if child.poll() is None:
                    child.kill()
    meta = json.loads((base.parent / "meta.json").read_text())
    audit = [s for s in errors.read_text().splitlines() if s.startswith("ruvue-vm ")]
    expected = (["ruvue-vm mount 0", "ruvue-vm unmount 0"] if meta["engine"] == "native"
                else ["ruvue-vm create", "ruvue-vm mount 1", "ruvue-vm unmount 1"])
    assert audit == expected, (base, audit)
    if idle:
        first, = log.read_text().splitlines()
        first = json.loads(first)
        assert first["type"] == "start" and len(quiet) >= 10
        result = dict(renderer=probe["device"](first, meta["requestedRenderer"]),
                      idleBytes=median(quiet), startMs=first["ns"]/1e6)
    else:
        result = probe["report"](log, moves, meta["requestedRenderer"])
        for line in log.read_text().splitlines():
            row = json.loads(line)
            if row["type"] == "worker":
                for key in ("vmPackets", "vmArgumentBytes", "vmResponseBytes", "hostCallbacks"):
                    assert row["native"][key] == 0, (key, row)
    assert result["renderer"] and peak > 0
    return dict(result, observedMs=(observed-start)*1000, peakBytes=peak)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rounds", type=int, default=30)
    parser.add_argument("--moves", type=int, default=1000)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    groups = {}
    for file in sorted(args.build.glob("*/meta.json")):
        meta = json.loads(file.read_text())
        host = Path(meta["exe"])
        assert meta["binary"] == hashlib.sha256(host.read_bytes()).hexdigest()
        assert meta["view"] == hashlib.sha256(host.with_suffix(".rvui").read_bytes()).hexdigest()
        folder = args.output / file.parent.name
        folder.mkdir()
        (folder / "meta.json").write_bytes(file.read_bytes())
        groups[folder.name] = dict(meta=meta, starts=[], idle=[])
    assert len({v["meta"]["requestedRenderer"] for v in groups.values()}) == 1
    assert len(groups) == 10 and len({v["meta"]["cli"] for v in groups.values()}) == 1
    pairs = sorted(name[:-4] for name in groups if name.endswith("-dev"))
    assert len(pairs) == 5
    for pair in pairs:
        a, b = (groups[pair + suffix]["meta"] for suffix in ("-dev", "-release"))
        assert a["binary"] != b["binary"] and a["view"] == b["view"], pair
    order = list(groups)
    renderer = None
    for stage, rounds in (("starts", args.rounds), ("idle", 3), ("drag", 1)):
        for number in range(rounds):
            for name in order:
                row = groups[name]
                item = measure(row["meta"]["exe"], args.output / name / f"{stage}-{number}",
                               args.moves if stage == "drag" else 3, stage == "idle")
                renderer = renderer or item["renderer"]
                assert item["renderer"] == renderer
                if stage == "drag":
                    row["drag"] = item
                else:
                    row[stage].append(item)
                (args.output / "samples.json").write_text(json.dumps(groups, indent=2))
            order = order[1:] + order[:1]
            print(stage, number + 1, flush=True)
    for name, row in groups.items():
        print(name, row["meta"]["bytes"], median(s["observedMs"] for s in row["starts"]),
              median(s["idleBytes"] for s in row["idle"]), row["drag"]["inputToPresent"])


if __name__ == "__main__":
    main()
