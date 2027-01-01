"""Verify the checked-in daily samples without rebuilding the application."""

import json
import os
import sys
from pathlib import Path

from results import keys, summarize

here = Path(__file__).resolve().parent
report = here / "daily.json"


def verify(data):
    baseline = json.loads((here / "evidence.json").read_text())["A"]["rows"]
    ref = {(x["key"], x["action"]): x for x in baseline}
    rows = data["rows"]
    assert [(x["key"], x["action"]) for x in rows] == [
        ("prime", "cold"),
        *list(ref)[:-3],
        ("standalone", "desktop"),
    ]
    for x in rows[1:-1]:
        old = ref[x["key"], x["action"]]
        assert old.get("hashes") == x.get("hashes")
        assert sorted(n for n, _ in old["calls"]) == sorted(n for n, _ in x["calls"])
    assert rows[-1]["key"] == "standalone" and any(
        name == "ruvis" for name, _ in rows[-1]["calls"]
    )
    for key in keys:
        previous = summarize(ref[key, "edit"])
        current = summarize(
            next(x for x in rows if x["key"] == key and x["action"] == "edit")
        )
        print(key, previous["wall"], current["wall"], current["link_sum"])
    profiles = data["profiles"]
    for i, name in enumerate(["Ruvue", "Rufluent", "Ruvis"] * 3):
        debug = 3 <= i < 6
        mode = "ui-debug" if debug else "ui-dev"
        row = profiles[f"{i}-{name}-{mode}"]
        assert row["debug"] == (2 if debug else 0)
        assert row["built"] > 0 if debug else row["built"] == 0
        assert row["units"] and row["artifacts"] >= len(row["units"])
    print("Daily and symbol profiles verified")


if __name__ == "__main__":
    if "--export" in sys.argv:
        root = Path(os.environ["BR_DAILY_ROOT"]) / "daily"
        data = {
            "rows": [
                json.loads(s) for s in (root / "samples.jsonl").read_text().splitlines()
            ],
            "profiles": json.loads((root / "isolation.json").read_text()),
        }
        verify(data)
        report.write_text(json.dumps(data, indent=2) + "\n")
    else:
        verify(json.loads(report.read_text()))
