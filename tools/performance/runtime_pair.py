"""Interleave immutable Release hosts. Copy each binary out of the host cache before running."""
import argparse
import json
from pathlib import Path
import platform

import psutil

from runtime_profile import CASES, SIZES, SCOPE, HERE, require, sample, save, sha, stats


def summarize(rows, rounds):
    groups = {}
    for size in SIZES:
        for case in CASES:
            subset = [r for r in rows if r["size"] == size and r["case"] == case]
            plain = [r for r in subset if r["phase"] == "plain"]
            reference = [r for r in subset if r["phase"] == "verify"]
            require(len(plain) == 4 * rounds and len(reference) == 2, (size, case))
            for row in subset:
                ref = reference[row["step"] % 2]
                require(row["pixels"] == ref["pixels"], (size, case, row["phase"]))
                if row["phase"] == "trace":
                    for key in SCOPE:
                        require(row["trace"][key] == ref["trace"][key], (size, case, key))
            result = {k: stats([r[k] for r in plain]) for k in ("ms", "private", "initial", "peak", "pixels")}
            trace = [r["trace"] for r in subset if r["phase"] == "trace"]
            if trace:
                require(len(trace) == 8, (size, case))
                for k in ("syncMs", "collectMs", "layoutMs", "paintMs", "planned", "collected", "painted"):
                    result[k] = stats([t[k] for t in trace])
                result["projectionNs"] = stats([t["worker"]["native"]["projectionNs"] for t in trace])
                counters = [r["trace"]["counts"] for r in subset if r["phase"] == "count"]
                require(len(counters) == 2 and all(len(c) == 20 for c in counters), case)
                for c in counters:
                    require(all(type(v) is int and v >= 0 for v in c), case)
                    require(c[12] > 0 and (case != "Dense" or sum(c[:12:2]) >= size), case)
                for k, i in (("getter", 0), ("local", 10), ("rowLoop", 15), ("compared", 17),
                             ("inPlace", 18), ("inPlaceBytes", 19)):
                    result[k] = stats([c[i] for c in counters])
                for start, key in enumerate(("copies", "bytes")):
                    result[key] = stats([sum(c[start:12:2]) for c in counters])
            groups[f"{size}-{case}"] = result
    return groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    for key in ("previous", "candidate", "previous_probe", "candidate_probe", "frames"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--history", type=Path)
    parser.add_argument("--rotate-all", action="store_true",
                        help="run six plain rounds so every action starts one batch")
    args = parser.parse_args()
    hosts = {"A": args.previous.resolve(), "B": args.candidate.resolve()}
    probes = {"A": args.previous_probe.resolve(), "B": args.candidate_probe.resolve()}
    if args.history:
        hosts["H"] = args.history.resolve()
    files = [*hosts.values(), *probes.values(), args.frames, Path(__file__), HERE/"runtime_profile.py",
             HERE/"Runtime.rv", HERE/"runtime.json"]

    def hashes():
        return {str(path): sha(path) for path in files}

    # Ruvis loads ICU beside the binary. Require the same data for every host.
    icu = {path.parent/"icudtl.dat" for path in (*hosts.values(), *probes.values())}
    require(len({sha(p) for p in icu}) == 1, "different ICU data")
    initial = hashes()
    require(len(set(initial.values())) == len(files), "duplicate input")
    frames = json.loads(args.frames.read_text(encoding="utf8"))
    out = args.out.resolve()
    out.mkdir(parents=True)
    samples = {v: [] for v in hosts}
    sequence = []
    icu_hash = sha(next(iter(icu)))

    def run(label, size, index, phase):
        name = f"{phase}-{size}-{index}-{label}"
        print(name, flush=True)
        binary = probes[label] if phase == "count" else hosts[label]
        jobs = [p.pid for p in psutil.process_iter(["name"]) if p.info["name"] in ("rustc.exe", "link.exe")]
        rows = sample(binary, size, index, "count" if phase == "verify" else phase,
                      out/(name+".log"), phase in ("count", "verify"))
        for row in rows:
            row["phase"] = phase
        sequence.append([name, jobs])
        save(out/(name+".json"), rows)
        samples[label].extend(rows)
        return rows

    # Alternate launch order, also reverse the history control's position.
    orders = ("HAB", "BAH", "HBA", "ABH")
    if args.rotate_all:
        orders += ("AHB", "BHA")
    for index, order in enumerate(orders):
        for size in SIZES:
            for label in order:
                if label in hosts:
                    run(label, size, index, "plain")
    for index, order in enumerate(("AB", "BA")):
        for size in SIZES:
            for label in order:
                run(label, size, index, "trace")
    for size in SIZES:
        for label in hosts:
            normal = run(label, size, 0, "verify")
            require([r["frame"] for r in normal] == frames[str(size)], (label, size))
            if label in probes:
                counted = run(label, size, 0, "count")
                for a, b in zip(normal, counted, strict=True):
                    require((a["frame"], a["pixels"]) == (b["frame"], b["pixels"]), label)
                    require(all(a["trace"][k] == b["trace"][k] for k in SCOPE), label)
    require(hashes() == initial and all(sha(p) == icu_hash for p in icu), "inputs changed")
    save(out/"comparison.json", dict(platform=platform.platform(), icu=icu_hash, inputs=initial, sequence=sequence,
         groups={k: summarize(v, len(orders)) for k, v in samples.items()}))


if __name__ == "__main__":
    main()
