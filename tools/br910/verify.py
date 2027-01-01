import json

from config import here, profiles, root
from results import keys, read, summarize


def extract(p):
    rows = read(p)
    assert rows[-1]["key"] == "standalone"
    inc = sorted(
        {
            path.name.rsplit("-", 1)[0]
            for path in (root / p / "build/debug/incremental").iterdir()
            if path.is_dir()
        }
    )
    variants = {}
    for n in ("base", "mixed"):
        g = json.loads((root / p / (n + ".json")).read_text())
        variants[n] = {
            k: [
                {key: r[key] for key in ("hash", "size", "path", "profile", "features")}
                for r in value
            ]
            for k, value in g.items()
        }
    return {"inc": inc, "variants": variants, "rows": rows}


def analyze(data):
    assert set(data) == set(profiles)
    stats = {}
    assert data["A"]["rows"][0]["key"] == "clean"
    baseline = data["A"]["rows"][0]["hashes"]
    for p, rec in data.items():
        rows = rec["rows"]
        sequence = [] if p == "A" else [("prime", "cold")]
        sequence.append(("clean", "check"))
        sequence.extend(
            (k, op)
            for k in ("vis", "core", "rt", "html", "button")
            for op in ("edit", "restore")
        )
        sequence.extend(
            [
                ("unified", "check"),
                ("mixed", "expand"),
                ("return", "check"),
                ("standalone", "test"),
            ]
        )
        assert [(r["key"], r["action"]) for r in rows] == sequence
        d = {}
        for x in rows:
            key = x["key"]
            if key in keys:
                key += "_" + x["action"]
            assert key not in d
            assert x["profile"] == p
            d[key] = summarize(x)
            if x["key"] in keys:
                assert d[key]["links"] == (1 if x["key"] == "html" else 2)
            if x["key"] in ("clean", "button", "html"):
                assert x["hashes"]
            if ("hashes" in x) and key != "button_edit":
                assert x["hashes"] == baseline
            if key == "button_edit":
                assert sorted(
                    file for file in baseline if x["hashes"][file] != baseline[file]
                ) == [
                    "crates/rufluent/ruvue-generated/views.rs",
                    "examples/buttons/target/ruvue/dynamic.rs",
                    "examples/buttons/target/ruvue/static.rs",
                ]
            if profiles[p][2]:
                assert (
                    x["cache"]["cache_errors"] == x["cache"]["cache_write_errors"] == 0
                )
            else:
                assert not x["cache"] and x["cache_bytes"] == 0
        for kind in ["edit", "restore"]:
            vals = [d[k + "_" + kind] for k in keys]
            assert sum(r["links"] for r in vals) == 9
            d[kind] = {
                k: round(sum(r[k] for r in vals), 2)
                for k in (
                    "wall",
                    "prep",
                    "link_sum",
                    "compile_sum",
                    "changed",
                    "rustc",
                    "links",
                )
            }
            if profiles[p][2]:
                for k in ["hits", "miss"]:
                    d[kind][k] = sum(r[k] for r in vals)
        assert all(
            d[k]["rustc"] == d[k]["links"] == 0 for k in ["clean", "unified", "return"]
        )
        assert d["mixed"]["rustc"] > 0
        assert d["standalone"]["links"] > 0
        assert "ruvis" in rec["variants"]["mixed"]
        assert "ruvis" not in rec["variants"]["base"]
        assert len(rec["variants"]["mixed"]) > len(rec["variants"]["base"])
        if p in "BCD":
            assert not rec["inc"], rec["inc"]
        if p in "AEF":
            assert {
                "ruvis",
                "ruvue_runtime",
                "ruvue_backend_ruvis",
                "rufluent",
            }.issubset(rec["inc"]), rec["inc"]
        if p == "F":
            assert "rufluent_buttons" not in rec["inc"]
        stats[p] = d
    return stats


if __name__ == "__main__":
    import sys

    if "--export" in sys.argv:
        all_data = {p: extract(p) for p in profiles}
        stats = analyze(all_data)
        (here / "evidence.json").write_text(
            json.dumps(all_data, sort_keys=True, ensure_ascii=False) + "\n"
        )
        (here / "summary.json").write_text(json.dumps(stats, indent=2) + "\n")
    else:
        assert analyze(json.loads((here / "evidence.json").read_text())) == json.loads(
            (here / "summary.json").read_text()
        )
    print("BR9-10 verified")
