import json

from lab import here
from report import rows, summary


def export():
    samples = rows("samples.jsonl")
    surface = rows("surface.jsonl")
    stats = {}
    for k in ["vis", "rt", "html", "core", "button", "css", "template", "text"]:
        group = [x for x in samples if x["key"] == k and x["n"] > 0]
        assert [x["n"] for x in group] == list(
            range(1, 4 if k in ("css", "template", "text") else 21)
        )
        stats[k] = summary(group)
        assert len([x for x in samples if x["key"] == k and x["n"] == -1]) == 1
        if k not in ("css", "template", "text"):
            items = [x for x in surface if x["key"] == k]
            assert [x["n"] for x in items] == ["prime", "clean", "api", "restore"]
            assert not items[1]["calls"]
            stats[k]["api"] = summary([items[2]])
    for items in [samples, surface]:
        for x in items:
            assert x["before"][1] >= sum(x["before"][0].values())
            assert x["after"][1] >= sum(x["after"][0].values())
            assert x["changed"][1] >= sum(x["changed"][0].values())
    assert not samples[1]["calls"]
    for name, items in [("samples", samples), ("surface", surface)]:
        (here / (name + ".jsonl")).write_text(
            "".join(json.dumps(x, sort_keys=True) + "\n" for x in items)
        )
    (here / "summary.json").write_text(json.dumps(stats, indent=2) + "\n")


if __name__ == "__main__":
    export()
