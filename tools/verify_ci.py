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


def renderer(path):
    """Check both host profiles and record the system font inputs on this Windows VM."""
    import hashlib
    import tomllib

    def manifest(file):
        return tomllib.loads(Path(file).read_text(encoding="utf8"))

    revision = output("git", "-C", path, "rev-parse", "HEAD").strip()
    expected = json.loads(Path("tools/ci-baseline.json").read_bytes())["renderer"]
    if revision != expected or revision != os.environ["RUVUE_PIN"]:
        raise ValueError("Wrong Ruvis checkout")
    source = manifest(Path(path) / "crates/ruvis/Cargo.toml")["package"]
    registry = manifest("crates/ruvue-build/src/registry-ruvis.toml")["package"]
    for key in ("name", "version"):
        if source[key] != registry[key]:
            raise ValueError(f"Ruvis {key} differs between the registry profile and the release source")
    if source["metadata"]["ruvis"] != registry["metadata"]["ruvis"]:
        raise ValueError("Ruvis capability mismatch")
    dep = manifest("crates/ruvue/Cargo.toml")["dependencies"]["ruvis"]
    if dep["version"] != "=" + source["version"]:
        raise ValueError("Ruvis dependency and release source versions differ")
    fonts = Path(os.environ["WINDIR"]) / "Fonts"
    evidence = dict(renderer=revision, version=source["version"], image=os.getenv("ImageVersion"),
                    language=output("pwsh", "-NoProfile", "-Command", "(Get-UICulture).Name").strip(),
                    locale=output("pwsh", "-NoProfile", "-Command", "(Get-Culture).Name").strip(),
                    fonts={f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(fonts.iterdir())
                           if f.is_file() and f.suffix.lower() in (".ttf", ".otf", ".ttc")})
    report = Path("target/verification/windows-fonts.json")
    report.parent.mkdir(exist_ok=True, parents=True)
    report.write_text(json.dumps(evidence, indent=2), encoding="utf8")
    print(f"Ruvis {source['version']} {revision}, {len(evidence['fonts'])} system font files")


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
    elif sys.argv[1] == "renderer":
        renderer(sys.argv[2])
    elif sys.argv[1] == "summary":
        summary(*sys.argv[2:])
    else:
        raise SystemExit("Expected scope, renderer or summary")
