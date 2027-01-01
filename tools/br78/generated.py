import json

from lab import here
from report import rows


def summarize():
    data = {}
    for (k, i), item in rows("files.jsonl"):
        if i >= 2:
            data.setdefault(k, {})[i] = item
    for k, g in data.items():
        files = list(next(iter(g.values())))
        print(
            k, len(g), {name: len({it[name][0] for it in g.values()}) for name in files}
        )
    (here / "generated.json").write_text(json.dumps(data, indent=1) + "\n")


if __name__ == "__main__":
    summarize()
