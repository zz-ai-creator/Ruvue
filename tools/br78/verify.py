import itertools
import json
from pathlib import Path

from report import summary

base = Path(__file__).resolve().parent


def load(name):
    return json.loads((base / name).read_text())


def rows(name):
    return [json.loads(x) for x in (base / name).read_text().splitlines()]


def check():
    graph = load("graph.json")
    assert {k: len(g["targets"]) for k, g in graph.items()} == {
        "Ruvue": 10,
        "Ruvis": 4,
        "Rufluent": 65,
    }
    assert {k: len(g["graph"]) for k, g in graph.items()} == {
        "Ruvue": 204,
        "Ruvis": 111,
        "Rufluent": 188,
    }
    samples = rows("samples.jsonl")
    surface = rows("surface.jsonl")
    for data in (samples[:115], samples[115:], surface):
        assert all(a["after"] == b["before"] for a, b in itertools.pairwise(data))
    keys = {"vis", "rt", "core", "html", "button"}
    stats = load("summary.json")
    assert set(stats) == keys | {"css", "template", "text"}
    assert len(samples) == 119 and len(surface) == 20
    for k in stats:
        items = [r for r in samples if r["key"] == k and r["n"] > 0]
        assert [r["n"] for r in items] == list(range(1, 21 if k in keys else 4))
        calc = summary(items)
        if k in keys:
            extra = [r for r in surface if r["key"] == k]
            assert [r["n"] for r in extra] == ["prime", "clean", "api", "restore"]
            assert extra[1]["calls"] == []
            calc["api"] = summary([extra[2]])
        else:
            assert all(not r["calls"] for r in items)
        assert calc == stats[k]
    assert sum(stats[k]["calls"]["link"] for k in keys) == 180
    generated = load("generated.json")
    for k in ["button", "html", "rt", "css", "template"]:
        items = generated[k]
        assert list(map(int, items)) == list(
            range(2, 4 if k in ("css", "template") else 21)
        )
        assert all(
            len({x[f][0] for x in items.values()}) == 1
            for f in items["2"]
            if "badges/" in f
        )
    rvui = "examples/buttons/target/ruvue/app.rvui"
    assert len({x[rvui][0] for x in generated["button"].values()}) == 1
    assert len({x[rvui][0] for x in generated["css"].values()}) == 2
    text = load("text.json")
    assert len({x[rvui][0] for x in text}) == 4 and text[0] == text[-1]
    print("BR7-8 verified")


if __name__ == "__main__":
    check()
