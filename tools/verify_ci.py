"""GitHub Actions planning and per-stage timing summaries."""
import json
import os
from pathlib import Path
import sys

from verify import affected, output
from ruvis_snapshot import LOCAL, verify_snapshot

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

    path = Path(path).resolve(strict=True)
    if path == (LOCAL / "crates/ruvis").resolve():
        path = path.parents[1]
    local = path == LOCAL.resolve()
    if local:
        if os.getenv("GITHUB_ACTIONS"):
            raise ValueError("A local Ruvis snapshot cannot authorize CI verification")
        revision = verify_snapshot(path)
    else:
        revision = output("git", "-C", path, "rev-parse", "HEAD").strip()
        expected = json.loads(Path("tools/ci-baseline.json").read_bytes())["renderer"]
        if revision != expected or revision != os.environ["RUVUE_PIN"]:
            raise ValueError("Wrong Ruvis checkout")
    upstream = manifest(path / "crates/ruvis/Cargo.toml")
    if set(upstream["features"]) != set(manifest("crates/ruvue-build/src/registry-ruvis.toml")["features"]):
        raise ValueError("Ruvis feature mismatch")
    source = upstream["package"]
    registry = manifest("crates/ruvue-build/src/registry-ruvis.toml")["package"]
    for key in ("name", "version"):
        if source[key] != registry[key]:
            raise ValueError(f"Ruvis {key} differs between the registry profile and the release source")
    if source["metadata"]["ruvis"] != registry["metadata"]["ruvis"]:
        raise ValueError("Ruvis capability mismatch")
    dep = manifest("crates/ruvue/Cargo.toml")["dependencies"]["ruvis"]
    if local:
        if (Path("crates/ruvue") / dep.get("path", "")).resolve() != path / "crates/ruvis":
            raise ValueError("The facade does not reference the verified Ruvis snapshot")
        pinned = None
    else:
        if dep.get("rev") != revision or dep.get("git") != "https://github.com/zz-ai-creator/Ruvis.git":
            raise ValueError("Ruvis Git dependency differs from the CI checkout")
        if output("git", "-C", path, "status", "--porcelain", "--untracked-files=all", "--",
                  "crates", "vendor", "Cargo.toml", "Cargo.lock", ".cargo").strip():
            raise ValueError("Ruvis source tree is dirty")
        pinned = f"git+{dep['git']}?rev={revision}#{revision}"
    for lock in [Path("Cargo.lock"), *sorted(Path("examples").glob("*/Cargo.lock"))]:
        packages = [pkg for pkg in manifest(lock)["package"]
                    if pkg["name"] == "ruvis" or pkg["name"].startswith("ruvis-")]
        if (any(pkg.get("source") != pinned for pkg in packages)
                or any(pkg["version"] != source["version"] for pkg in packages if pkg["name"] == "ruvis")):
            raise ValueError(f"Unexpected Ruvis dependency in {lock}")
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


def inspector_host(report, engine):
    import tomllib

    exe = Path(report["executable"])
    if report["ok"] is not True or report["engine"] != engine or not exe.is_file():
        raise ValueError(f"Missing {engine} Inspector host")
    manifest = tomllib.loads(exe.with_name("Cargo.toml").read_text(encoding="utf8"))
    code = exe.with_name("main.rs").read_text(encoding="utf8")
    if ("inspector-live" not in manifest["dependencies"]["ruvis"]["features"]
            or "scene.start_inspector()" not in code
            or 'scene.set_inspector_provider("ruvue",Some(data))' not in code):
        raise ValueError(f"Uninstrumented {engine} host")
    if engine == "native":
        view = Path(report["view"])
        if (report["execution"] != "rust-view" or view != exe.with_suffix(".rvui")
                or not view.is_file() or not view.stat().st_size):
            raise ValueError("Missing generated Rust view")


def build_identity(version, number, attempt, revision, target):
    import re
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or min(number, attempt) < 1:
        raise ValueError("Expected a stable package version and positive run counters")
    build = f"{version}.{number}"
    return build, f"Ruvue-{build}-{target}-{revision[:12]}-r{attempt}"


def stage_cli():
    import hashlib
    import shutil
    import tomllib
    env = os.environ
    revision = output("git", "rev-parse", "HEAD")
    version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf8"))["workspace"]["package"]["version"]
    ref = env["GITHUB_REF"]
    if revision != env["GITHUB_SHA"] or (ref.startswith("refs/tags/v") and ref != f"refs/tags/v{version}"):
        raise ValueError("Release tag, package or checkout mismatch")
    attempt = int(env["GITHUB_RUN_ATTEMPT"])
    rustc = output("rustc", "-vV")
    target = next(line[6:] for line in rustc.splitlines() if line.startswith("host: "))
    build, name = build_identity(version, int(env["GITHUB_RUN_NUMBER"]), attempt, revision, target)
    meta = dict(version=version, build=build, revision=revision, ref=ref, target=target,
                workflow=env["GITHUB_WORKFLOW"], run_id=env["GITHUB_RUN_ID"],
                attempt=attempt, rustc=rustc, profile="release")
    dest = Path(env["RUNNER_TEMP"]) / name
    dest.mkdir()
    cli = dest / "ruvue.exe"
    shutil.copyfile("target/release/ruvue.exe", cli)
    expected = json.loads(Path("target/css-seal/desktop.json").read_bytes())["cli_sha256"]
    if hashlib.sha256(cli.read_bytes()).hexdigest() != expected:
        raise ValueError("CLI differs from desktop verification")
    shutil.copyfile("LICENSE", dest / "LICENSE")
    (dest / "build.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf8")
    hashes = [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in sorted(dest.iterdir())]
    (dest / "SHA256SUMS").write_text("".join(hashes), encoding="ascii", newline="\n")
    with open(env["GITHUB_OUTPUT"], "a", encoding="utf8") as out:
        print(f"name={name}", file=out)
        print(f"path={dest}", file=out)
    with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as out:
        print(f"### {name}\n\nVerified CLI SHA-256: {expected}", file=out)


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
        status = "L3 receipt" if s.get("receipt") else s["status"]
        rows.append(f"| {name} | {status} | {timings[name]} | {old.get(name, '-')} | "
                    f"{s.get('compiled','-')} | {s.get('fresh','-')} | {s.get('link_targets','-')} |")
    print("\n".join(rows))
    Path(previous).parent.mkdir(exist_ok=True, parents=True)
    Path(previous).write_text(json.dumps(timings), encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1] == "stage-cli":
        stage_cli()
    elif sys.argv[1] == "renderer":
        renderer(sys.argv[2])
    elif sys.argv[1] == "inspector":
        for file, engine in (("build.json", "native"), ("ts.json", "quickjs")):
            inspector_host(json.loads((Path(sys.argv[2]) / file).read_bytes()), engine)
    elif sys.argv[1] == "summary":
        summary(*sys.argv[2:])
    else:
        raise SystemExit("Expected stage-cli, renderer, inspector or summary")
