"""GitHub Actions planning and per-stage timing summaries."""
import json
import os
from pathlib import Path
import sys
import subprocess

from verify import affected, changed, output

GROUPS = {
    "syntax": {"ruvue-parser", "ruvue-compiler", "ruvue-css"},
    "renderer": {"ruvue-backend-ruvis", "ruvue-build"},
    "runtime": {"ruvue-runtime", "ruvue-web", "ruvue-view", "ruvue-quickjs"},
    "application": {"ruvue", "ruvue-cli"},
}


def matrix(metadata, files=None):
    members = {p["name"] for p in metadata["packages"]}
    selected = affected(metadata, files, [], True) if files else None
    required = set(selected or members)
    groups = {**GROUPS, "other": members - set.union(*GROUPS.values())}
    return {"include": [{"module": name, "packages": sorted(packages & required)}
                        for name, packages in groups.items() if packages & required]}


def summary(path, previous):
    report = json.loads(Path(path).read_bytes())
    if Path(previous).is_file():
        old = json.loads(Path(previous).read_bytes())
    else:
        old = {}
    rows = ["| Stage | Status | Seconds | Previous | Built | Fresh | Linked executables |",
            "|---|---|---:|---:|---:|---:|---:|"]
    timings = {}
    for s in report["stages"]:
        name = s["name"]
        timings[name] = s.get("seconds")
        rows.append(f"| {name} | {s['status']} | {timings[name]} | {old.get(name, '-')} | "
                    f"{s.get('compiled','-')} | {s.get('fresh','-')} | {s.get('link_targets','-')} |")
    print("\n".join(rows))
    Path(previous).parent.mkdir(exist_ok=True, parents=True)
    Path(previous).write_text(json.dumps(timings), encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1] == "scope":
        graph = json.loads(output("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"))
        base = os.environ.get("PR_BASE")
        try:
            files = changed(base) if base else None
        except subprocess.CalledProcessError:
            files = None
        broad = not files or not affected(graph, files, [], True)
        print(json.dumps(matrix(graph, files)))
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as stream:
            print("broad=" + str(broad).lower(), file=stream)
            print("full=" + os.environ["FULL"].lower(), file=stream)
    elif sys.argv[1] == "summary":
        summary(*sys.argv[2:])
    else:
        raise SystemExit("Expected scope or summary")
