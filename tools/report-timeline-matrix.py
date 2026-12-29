"""Cross-check the raw desktop traces and summarize accepted timeline measurements."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import runpy

probe = runpy.run_path(str(Path(__file__).with_name("check-timeline-window.py")))


def summarize(folder, data):
    assert len(data["starts"]) >= 30 and len(data["idle"]) >= 3
    meta = data["meta"]
    native = meta["engine"] == "native"
    expected = ["ruvue-vm mount 0", "ruvue-vm unmount 0"] if native else [
        "ruvue-vm create", "ruvue-vm mount 1", "ruvue-vm unmount 1"]
    samples = {}
    hashes = {}
    for stage in ("starts", "idle", "drag"):
        rows = [data[stage]] if stage == "drag" else data[stage]
        for index, recorded in enumerate(rows):
            name = f"{stage}-{index}"
            path = folder / (name + ".jsonl")
            hashes[name] = sha256(path.read_bytes()).hexdigest()
            audit = (folder / (name + ".stderr")).read_text().splitlines()
            assert [s for s in audit if s.startswith("ruvue-vm ")] == expected
            if stage == "idle":
                first, = path.read_text().splitlines()
                frame = json.loads(first)
                assert frame["type"] == "start" and frame["ns"] / 1e6 == recorded["startMs"]
                assert probe["device"](frame, meta["requestedRenderer"]) == recorded["renderer"]
                assert 0 < recorded["idleBytes"] <= recorded["peakBytes"]
                continue
            checked = probe["report"](path, recorded["count"], meta["requestedRenderer"])
            for key, value in checked.items():
                assert json.loads(json.dumps(value)) == recorded[key], (name, key)
            if stage == "drag":
                assert checked["count"] >= 1000
                for line in path.read_text().splitlines():
                    event = json.loads(line)
                    if event["type"] != "worker":
                        continue
                    for key in ("vmPackets", "vmArgumentBytes", "vmResponseBytes", "hostCallbacks"):
                        assert event["native"][key] == 0
                    for key in ("bytes", "entries", "evaluated", "reused"):
                        samples.setdefault(key, Counter())[event[key]] += 1
    starts = data["starts"]
    return dict(exeMiB=meta["bytes"] / 2**20, firstObservedMs=starts[0]["observedMs"],
                medianObservedMs=median(s["observedMs"] for s in starts),
                slowestObservedMs=max(s["observedMs"] for s in starts),
                medianInternalMs=median(s["startMs"] for s in starts),
                medianIdleMiB=median(s["idleBytes"] for s in data["idle"]) / 2**20,
                peakMiB=max(s["peakBytes"] for s in [*starts, *data["idle"], data["drag"]]) / 2**20,
                drag=data["drag"], worker=samples, hashes=hashes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("--summary", type=Path, help="Export portable results without local paths")
    args = parser.parse_args()
    folder = args.samples
    data = json.loads((folder / "samples.json").read_text())
    assert len(data) == 10
    assert len({row["renderer"] for group in data.values()
                for row in [*group["starts"], *group["idle"], group["drag"]]}) == 1
    summary = {key: summarize(folder / key, group) for key, group in data.items()}
    (folder / "verified.json").write_text(json.dumps(summary, indent=2))
    if args.summary:
        portable = {}
        for key, row in summary.items():
            source = data[key]
            meta = source["meta"]
            portable[key] = {
                "artifacts": {k: meta[k] for k in ("cli", "binary", "view", "bytes")},
                "startsMs": [s["observedMs"] for s in source["starts"]],
                "idleBytes": [s["idleBytes"] for s in source["idle"]],
                "dragSha256": row["hashes"]["drag-0"],
                **{k: v for k, v in row.items() if k != "hashes"},
            }
        args.summary.write_text(json.dumps(portable, indent=2) + "\n")
    for key, s in summary.items():
        values = [s[k] for k in ("exeMiB", "medianObservedMs", "medianInternalMs",
                                 "medianIdleMiB", "peakMiB")]
        values.extend(s["drag"]["inputToPresent"][f"p{p}Ms"] for p in (50, 95, 99))
        print("|", key, "|", " | ".join(f"{v:.2f}" for v in values), "|")


if __name__ == "__main__":
    main()
