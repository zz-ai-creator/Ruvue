"""Validate M27 desktop probe outputs and archive timing and process evidence."""
import csv
import json
import math
import re
import sys
from pathlib import Path


def percentile(values, fraction):
    return sorted(values)[math.ceil(len(values) * fraction) - 1]


def report(file):
    lines = file.read_text(encoding="utf-8-sig").splitlines()
    if not lines or not lines[-1].startswith("{"):
        raise ValueError(f"Incomplete probe in {file}")
    result = json.loads(lines[-1])
    identity = result["evidence"]
    if not (result["ok"] and identity["wrapper"] and identity["processes"] == 2):
        raise ValueError(f"Missing compiler or process probe in {file}")
    log = Path(result["log"])
    trace = log.read_text(encoding="utf-8")
    root = "RootScript" in file.name
    long = "Saves1000" in file.name
    scripted = "Mixed" in file.name
    if trace.count("ruvue-vm create") != int(scripted):
        raise ValueError(f"Unexpected VM count in {log}")
    with (log.parent / "samples.csv").open(encoding="utf-8-sig") as stream:
        # Windows PowerShell 5.1 writes the CLR type before the CSV header.
        if not stream.readline().startswith("#TYPE "):
            stream.seek(0)
        rows = list(csv.DictReader(stream))
    if not scripted:
        rows = rows[1:]  # native warmup
    if len(rows) != (1000 if long else 90 if root else 30):
        raise ValueError(f"Missing samples in {file}")
    stats = re.findall(r"watch bytes=(\d+) decode_us=(\d+) trial_us=(\d+) apply_us=(\d+) prior_refs=(\d+) reused=(\d+) mounted=(\d+) clocks=(\d+)", trace)
    frames = [tuple(map(int, frame)) for frame in stats]
    if len(frames) < len(rows) or any(frame[4] for frame in frames):
        raise ValueError(f"Missing revisions or retained document in {log}")
    revisions = [int(v) for v in re.findall(r"applied view revision (\d+)", trace)]
    if revisions != list(range(1, len(frames) + 1)):
        raise ValueError(f"Revision sequence in {log}")
    audit = [json.loads(line[16:]) for line in trace.splitlines() if line.startswith("ruvue-instances ")]
    accepted = [a for a in audit if a["phase"] == "accepted"]
    if audit and (len(accepted) != len(frames) or any(
        len(a["live"]) != (1 if root else 2)
        or set(a["live"]) != {owner[0] for owner in a["owners"]}
        for a in accepted
    )):
        raise ValueError(f"Instance ownership in {log}")
    detail = dict(identity, commits=len(frames), audited=len(accepted),
                  bytes=sum(f[0] for f in frames), max_clocks=max(f[7] for f in frames),
                  decode_trial_apply_p95_us=[percentile([f[i] for f in frames], .95) for i in (1, 2, 3)])
    if "Pure" in file.name:
        detail["idle"] = json.loads((log.parent / "idle.json").read_text(encoding="utf-8-sig"))
        if detail["bytes"] <= 128 << 20:
            raise ValueError(f"Payload too small in {file}")
    for row in rows:
        row["case"] = file.stem[2:]
        row.setdefault("kind", "script" if scripted else "native")
    for kind in sorted({r["kind"] for r in rows}):
        values = [int(r["ms"]) for r in rows if r["kind"] == kind]
        print(file.stem, kind, percentile(values, .5), percentile(values, .95), max(values))
    return rows, detail


def main(folder, output):
    evidence = {}
    samples = []
    for file in sorted(folder.glob("t-*Saves*.log")):
        if not re.search(r"-Saves(30|1000)(-|$)", file.stem):
            continue
        rows, detail = report(file)
        evidence[file.stem[2:]] = detail
        samples.extend(rows)
    if len(evidence) != 16 or len(samples) != 6780:
        raise ValueError("Expected 8 pure root, 2 native, 4 pure tree and 2 mixed runs")
    output.with_suffix(".json").write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8", newline="\n")
    with output.with_suffix(".csv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, "case kind revision ms private cli rss handles".split(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(samples)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
