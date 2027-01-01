"""Compare Cargo records for the isolated daily and symbol builds."""

import json
import os
import subprocess as sp
from pathlib import Path

from config import lab
from daily import configure

root = Path(os.environ["BR_DAILY_ROOT"]).resolve()
group = configure(root)
if (
    json.loads((group / "samples.jsonl").read_text().splitlines()[-1])["key"]
    != "standalone"
):
    raise RuntimeError("Run the daily workload first")
from series import snapshot, totals

report = {}
for mode in ("ui-dev", "ui-debug", "ui-dev"):
    for name, extra in (
        ("Ruvue", []),
        ("Rufluent", ["-p", "rufluent-buttons", "-p", "rufluent-badges"]),
        ("Ruvis", []),
    ):
        proc = sp.run(
            ["cargo", mode, "--message-format=json", *extra],
            cwd=root / name,
            stdout=sp.PIPE,
            check=True,
        )
        data = [json.loads(line) for line in proc.stdout.splitlines()]
        artifacts = [r for r in data if r["reason"] == "compiler-artifact"]
        units = [
            r
            for r in artifacts
            if r["target"]["name"]
            in {"ruvue", "ruvis", "rufluent", "rufluent-buttons", "rufluent-badges"}
        ]
        assert units and (mode != "ui-dev" or all(r["fresh"] for r in artifacts))
        for r in units:
            assert r["profile"]["debuginfo"] == (2 if mode == "ui-debug" else 0), r[
                "profile"
            ]
            assert r["profile"]["debug_assertions"]
            assert all(
                Path(file).is_relative_to(
                    lab.t / ("dev-debug" if mode == "ui-debug" else "debug")
                )
                for file in r["filenames"]
            )
        report[f"{len(report)}-{name}-{mode}"] = {
            "artifacts": len(artifacts),
            "built": sum(not r["fresh"] for r in artifacts),
            "units": sorted(r["target"]["name"] for r in units),
            "debug": units[0]["profile"]["debuginfo"],
            "bytes": totals(snapshot())[1],
        }
        print(name, mode, report[list(report)[-1]], flush=True)
(group / "isolation.json").write_text(json.dumps(report, indent=2))
