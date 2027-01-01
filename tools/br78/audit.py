import collections
import hashlib
import json
import tomllib

from lab import here, pinned, root, sp


def audit(repo):
    cwd = root / repo
    cmd = [
        "cargo",
        "metadata",
        "--locked",
        "--offline",
        "--filter-platform",
        "x86_64-pc-windows-msvc",
        "--format-version",
        "1",
    ]
    if repo == "Ruvis":
        cmd += ["--features", "ruvis/desktop"]
    data = json.loads(sp.check_output(cmd, cwd=cwd))
    packages = {p["id"]: p for p in data["packages"]}
    name = {k: p["name"] + "@" + p["version"] for k, p in packages.items()}
    assert len(set(name.values())) == len(name)
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    result = {}
    for k, n in nodes.items():
        deps = collections.defaultdict(list)
        for d in n["deps"]:
            for kind in d["dep_kinds"]:
                deps[kind["kind"] or "normal"].append(name[d["pkg"]])
        result[name[k]] = {
            "edges": {kind: sorted(set(items)) for kind, items in deps.items()},
            "features": n["features"],
        }
    targets = collections.Counter()
    members = {}
    for k in data["workspace_members"]:
        p = packages[k]
        entries = [(t["kind"][0], t["name"], t["test"]) for t in p["targets"]]
        targets.update(t[0] for t in entries)
        members[p["name"]] = entries
    print(repo, len(nodes), len(members), targets)
    for k in result:
        if k.split("@")[0] in (
            "ruvue-cli",
            "ruvue-runtime",
            "ruvue",
            "ruvue-backend-ruvis",
            "rufluent",
            "rufluent-buttons",
            "ruvis",
        ):
            print(
                k,
                [
                    item
                    for item in result[k]["edges"].get("normal", [])
                    if item.startswith("ru")
                ],
            )
    return {
        "revision": pinned()[repo],
        "lock": hashlib.sha256((cwd / "Cargo.lock").read_bytes()).hexdigest(),
        "targets": members,
        "graph": result,
    }


if __name__ == "__main__":
    result = {repo: audit(repo) for repo in ["Ruvis", "Ruvue", "Rufluent"]}
    manifest = tomllib.loads((root / "Rufluent/crates/rufluent/Cargo.toml").read_text())
    print("components", len(manifest["package"]["metadata"]["ruvue"]["components"]))
    (here / "graph.json").write_text(
        json.dumps(result, sort_keys=True, indent=1) + "\n"
    )
