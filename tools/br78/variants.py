import collections
import json

from lab import here, t


def variants():
    groups = collections.defaultdict(list)
    for file in sorted((t / "debug/build").glob("*/*/fingerprint/lib-*.json")):
        path = file.parents[1]
        data = json.loads(file.read_text())
        artifacts = list(path.rglob("*.rlib"))
        if not artifacts:
            continue
        record = {
            k: data[k]
            for k in (
                "features",
                "profile",
                "target",
                "path",
                "rustflags",
                "config",
                "rustc",
            )
        }
        record["deps"] = {d[1]: d[3] for d in data["deps"]}
        record["size"] = sum(x.stat().st_size for x in artifacts)
        record["hash"] = path.name
        groups[path.parent.name].append(record)
    return {k: g for k, g in groups.items() if len(g) > 1}


if __name__ == "__main__":
    data = variants()
    print(len(data))
    for k, g in data.items():
        if not k.startswith("ru"):
            continue
        diff = lambda field, g=g: len({str(d.get(field)) for d in g}) > 1
        deps = sorted(
            {n for d in g for n in d["deps"] if len({r["deps"].get(n) for r in g}) > 1}
        )
        print(k, [field for field in g[0] if diff(field)], deps)
    (here / "variants.json").write_text(
        json.dumps(data, indent=1, sort_keys=True) + "\n"
    )
