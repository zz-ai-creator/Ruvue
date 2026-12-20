"""Audit an RV-Explorer M3.1 benchmark directory without running the application."""
from pathlib import Path
import hashlib
import json
import math
import sys

VERSIONS = ("M2.2", "M3.1.1")
RUNS = {
    "measured": {"home": 6, "10k": 6, "100k": 6, "enter": 6, "full": 3},
    "short": {"full": 4},
    "enter100": {"enter": 5},
}


def distribution(values):
    data = sorted(values)
    if not data or any(type(x) not in (float, int) or not math.isfinite(x) or x < 0 for x in data):
        raise ValueError("expected finite nonnegative samples")

    def quantile(p):
        i = (len(data) - 1) * p
        a = math.floor(i)
        return round(data[a] + (data[math.ceil(i)] - data[a]) * (i - a), 4)

    return dict(n=len(data), p50=quantile(.5), p95=quantile(.95), maximum=data[-1])


def read_runs(raw, suite):
    expected = {(v, s, i) for v in VERSIONS for s, n in RUNS[suite].items() for i in range(n)}
    rows = {}
    for line in raw.splitlines():
        r = json.loads(line)
        v, s, i = key = r["ver"], r["large"], r["n"]
        if key not in expected or key in rows:
            raise ValueError(f"unexpected or duplicate run {key}")
        counts = (12 if suite == "short" else 104, 10) if s == "full" else (0, 0)
        if (len(r["pages"]), len(r["back"])) != counts:
            raise ValueError(f"incomplete scroll run {key}")
        if len(r["m"]) != 3 or len(r["end"]) != 3:
            raise ValueError(f"incomplete memory samples {key}")
        distribution([r["start"], r["cpu"], *r["m"], *r["end"], *r["pages"], *r["back"]])
        rows[key] = r
    if expected - rows.keys():
        raise ValueError(f"missing runs {expected - rows.keys()}")
    return rows


def audit(root):
    folder = root / "target/m31"
    binaries = []
    for v in VERSIONS:
        exe = root / f"dist/RV-Explorer-{v}-release-win-x64/RV-Explorer.exe"
        binaries.append(hashlib.sha256(exe.read_bytes()).hexdigest())
    if binaries != json.loads((folder / "versions.json").read_bytes()):
        raise ValueError("benchmark EXE hashes changed")
    result = {"exe_sha256": dict(zip(VERSIONS, binaries)), "inputs": {}, "completed": {}}
    for suite, scenarios in RUNS.items():
        raw = (folder / f"{suite}.jsonl").read_bytes()
        result["inputs"][suite] = hashlib.sha256(raw).hexdigest()
        rows = read_runs(raw, suite)
        for s, count in scenarios.items():
            for v in VERSIONS:
                runs = [rows[v, s, i] for i in range(count)]
                out = result["completed"][f"{suite}/{s}/{v}"] = {}
                for field in ("start", "cpu"):
                    out[field + ("_ms" if field == "start" else "_s")] = distribution(
                        [r[field] for r in runs])
                for field, idx, name in (("m", 0, "initial_ws"), ("m", 1, "initial_private"),
                                         ("end", 0, "end_ws"), ("end", 1, "end_private"),
                                         ("end", 2, "peak_ws")):
                    out[name + "_mib"] = distribution([r[field][idx] for r in runs])
                if s == "full":
                    for direction in ("pages", "back"):
                        out[direction + "_ms"] = distribution(
                            [x for r in runs for x in r[direction]])
                    if suite == "short":
                        out["roundtrip_samples_ms"] = distribution(
                            [x for r in runs for x in r["pages"] + r["back"]])
    return result


if __name__ == "__main__":
    print(json.dumps(audit(Path(sys.argv[1])), indent=2))
