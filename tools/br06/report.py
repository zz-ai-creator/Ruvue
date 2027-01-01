"""Aggregate original linker observations, keeping wall and summed linker times separate."""

import hashlib
import json
from statistics import median

from bench import HERE, LAB, write
from measure import binary, timed

GROUPS = ["A6", "B6", "B7", "C6", "D6", "E6", "F6"]


def collect():
    result = {}
    runtime = json.loads((LAB / "runtime.json").read_bytes())
    for g in GROUPS:
        d = LAB / g
        base = json.loads((d / "base.json").read_bytes())
        cold = timed(d, "cold")
        info = base["info"]
        app = "br-app.exe"
        dependencies = info["imports"]
        reached = {app}
        for _ in dependencies:
            reached.update(
                name
                for dep in list(reached)
                for name in dependencies[dep]
                if name in dependencies
            )
        assert set(dependencies) == reached
        assert ("br_skia.dll" in reached) == (g[0] in "CDE")
        assert ("ruvis.dll" in reached) == (g[0] in "DE")
        assert ("ruvue_runtime.dll" in reached) == (g[0] == "E")
        if g[0] in "ABF":
            assert not any(
                n.startswith(("br_", "ruvis", "ruvue", "std-"))
                for n in dependencies[app]
            )
        # Exclude manually staged runtime payloads from the Cargo target measurement.
        disk = base["disk"]
        for f in ("br_skia.dll",):
            if (binary(d) / f).exists():
                disk -= (binary(d) / f).stat().st_size
        source = (
            (d / "src/probe/src/main.rs")
            .read_text()
            .removeprefix("extern crate br_sdk;\n")
        )
        canonical = (
            (HERE / "main.rs").read_text().replace("black_box(17)", "black_box(20)")
        )
        assert source == canonical, g
        timings = runtime[g]
        assert len(timings) == 11 and all(r[5] == 128 and r[-1] == 20 for r in timings)
        item = {
            "coldMs": cold["ms"],
            "coldLinkSumMs": round(sum(cold["links"]), 2),
            "coldRustcNamed": len(cold["rustc"]),
            "buildBytes": disk,
            "deployBytes": sum(info["bytes"].values()),
            "artifacts": info,
            "runMedianMs": dict(
                zip(
                    ["process", "init", "draw", "transfer", "scene"],
                    (round(median(r[i] for r in timings), 4) for i in range(5)),
                )
            ),
            "edit": {},
        }
        if g in ("E6", "F6"):
            summary, sample = (d / "address-final.txt").read_text().splitlines()
            assert summary == "128 moved 128 distinct controls"
            assert [int(x) for x in sample.split()[3:5]] == [128, 3140154903525987087]
            assert [int(x) for x in sample.split()[-2:]] == [3411346067373170688, 20]
            item["address"] = [summary, sample]
        assert all(
            row[6:] == [3140154903525987087, 3411346067373170688, 20] for row in timings
        )
        records = json.loads((d / "edit.json").read_bytes())
        for kind in ("warm", "app", "runtime", "ruvis"):
            trials = []
            for i in range(3):
                tag = kind + str(i)
                row = timed(d, tag)
                row["changedBytes"] = records[tag]["changed"]
                lines = [
                    json.loads(l)
                    for l in (d / (tag + ".jsonl")).read_bytes().splitlines()
                ]
                assert lines[-1]["success"]
                row["built"] = sorted(
                    m["target"]["name"]
                    for m in lines
                    if m["reason"] == "compiler-artifact" and not m["fresh"]
                )
                assert (
                    (not row["built"] and not row["links"])
                    if kind == "warm"
                    else row["links"] and row["rustc"]
                )
                trials.append(row)
            item["edit"][kind] = trials
        result[g] = item
    assert all("address" in result[g] for g in ["E6", "F6"])
    sdk = LAB / "native"
    payload = {
        "sourceSha256": hashlib.sha256(canonical.encode()).hexdigest(),
        "nativeSeconds": float((sdk / "native.time").read_text()),
        "sharedFiles": {p.name: p.stat().st_size for p in sdk.glob("br_skia.*")},
        "samples": result,
        "runs": runtime,
    }
    write(HERE / "results.json", json.dumps(payload, indent=2) + "\n")
    for g, x in result.items():
        print(
            g,
            round(x["coldMs"] / 1000, 2),
            round(x["buildBytes"] / 2**20),
            round(x["deployBytes"] / 2**20, 2),
            *[
                (
                    kind,
                    round(median(r["ms"] for r in trials)),
                    round(median(sum(r["links"]) for r in trials)),
                    len(trials[0]["links"]),
                )
                for kind, trials in x["edit"].items()
            ],
        )


if __name__ == "__main__":
    collect()
