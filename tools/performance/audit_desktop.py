"""Inventory a generated desktop host offline. An inventory cannot clear distribution."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
ANGLE = {"libegl.dll", "libglesv2.dll"}
FONT_TYPES = {".otf", ".ttf", ".ttc", ".woff", ".woff2"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cargo_packages(metadata):
    """Separate normal reachability from build-only dependencies; skip dev edges."""
    graph = metadata["resolve"]
    by_id = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in graph["nodes"]}
    root = graph["root"]
    seen = set()
    pending = [(root, False)]
    while pending:
        key, building = pending.pop()
        if (key, building) in seen:
            continue
        seen.add((key, building))
        for edge in nodes[key]["deps"]:
            for dep in edge["dep_kinds"]:
                if dep["kind"] in (None, "build"):
                    pending.append((edge["pkg"], building or dep["kind"] == "build"))
    result = []
    for key in {k for k, _ in seen} - {root}:
        p = by_id[key]
        result.append(dict(name=p["name"], version=p["version"],
                           buildOnly=(key, False) not in seen,
                           license=p.get("license"),
                           licenseFile=bool(p.get("license_file")),
                           links=p.get("links")))
    return sorted(result, key=lambda p: (p["name"], p["version"])), nodes[root]["features"]


def dumpbin():
    tool = shutil.which("dumpbin")
    if tool or os.name != "nt":
        return tool
    base = os.environ.get("ProgramFiles(x86)")
    if base:
        locator = Path(base) / "Microsoft Visual Studio/Installer/vswhere.exe"
        if locator.is_file():
            found = subprocess.check_output(
                [locator, "-latest", "-products", "*", "-find",
                 r"VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe"], text=True)
            return next(iter(found.splitlines()), None)
    return None


def imports(tool, binary):
    output = subprocess.check_output([tool, "/nologo", "/dependents", binary],
                                     text=True, errors="replace")
    return sorted(set(re.findall(r"(?im)^\s*([\w.-]+\.dll)\s*$", output.lower())))


def family_stacks(source):
    """Report literal generated requests. Actual selected faces require runtime evidence."""
    stacks = set()
    for request in re.findall(r"families:\s*vec!\[(.*?)\]", source):
        names = re.findall(r'"([^"\\]*)"\.into\(\)', request)
        if names:
            stacks.add(tuple(names))
    return sorted(stacks)


def inspection(binary, renderer, engine, metadata, target, tool):
    folder = binary.parent
    packages, features = cargo_packages(metadata)
    normal = {p["name"] for p in packages if not p["buildOnly"]}
    problems = []
    if "ruvis" not in normal or "winit" not in normal:
        problems.append("Expected a desktop host")
    actual = normal & {"ruvue-quickjs", "ruvue-v8"}
    if actual != (set() if engine == "native" else {"ruvue-" + engine}):
        problems.append("Unexpected script engine")
    gpu = renderer == "gles"
    if gpu != ("gles" in features) or gpu != ("ruvis-gles" in normal):
        problems.append("Unexpected renderer features")
    if any(re.fullmatch(r"(?:ruvue-backend-|i-)?slint(?:-.*)?", n) for n in normal):
        problems.append("Retired dependency detected")

    # Hash the inputs, sidecars and local resources, never absolute manifest paths.
    files = {}
    for item in sorted(folder.rglob("*")):
        if item.is_file() and item.name != "build.lock":
            key = item.relative_to(folder).as_posix()
            files[key] = dict(bytes=item.stat().st_size, sha256=digest(item))
    dlls = {k.lower() for k in files if "/" not in k and k.lower().endswith(".dll")}
    if gpu and not ANGLE <= dlls:
        problems.append("Missing ANGLE DLL pair beside executable")
    if any(not value["bytes"] for key, value in files.items()
           if key == binary.name or key.lower() in ANGLE):
        problems.append("Empty executable or ANGLE file")
    if not gpu and ANGLE & dlls:
        problems.append("Unexpected ANGLE sidecar in software host")
    ruvis = next((Path(p["manifest_path"]).parent for p in metadata["packages"]
                  if p["name"] == "ruvis"), None)
    notices = {"LICENSE-Ruvue.txt": ROOT / "LICENSE",
               "LICENSE-Ruvis.txt": ruvis / "LICENSE" if ruvis else None}
    for name, source in notices.items():
        if (not source or not source.is_file() or name not in files or
                source.read_text(encoding="utf8") != (folder / name).read_text(encoding="utf8")):
            problems.append("Missing or stale " + name)

    native = {}
    if tool:
        for key in files:
            if key == binary.name or key.lower().endswith(".dll"):
                native[key] = imports(tool, folder / key)
    source = (folder / "main.rs").read_text(encoding="utf8")
    if "vcruntime140.dll" in native.get(binary.name, []):
        runtime = ["Verify the Visual C++ runtime prerequisite on the target"]
    else:
        runtime = []
    review = runtime + ["Collect applicable notices for Cargo packages and native libraries",
              "Review system font selection, fallback and rights to shipped assets"]
    if engine != "native":
        review.append("Review upstream " + engine + " binaries, bindings and embedded code")
    if gpu:
        review.append("Verify ANGLE pair provenance, licenses and dependent libraries")
    if not tool:
        review.append("Native imports unavailable")
    return dict(version=1, target=target, renderer=renderer, engine=engine,
                files=files, packages=packages, directImports=native,
                requestedFontStacks=family_stacks(source),
                fontFiles=[k for k in files if Path(k).suffix.lower() in FONT_TYPES],
                embeddedSvgSites=source.count("Image::svg("),
                missingLicenseMetadata=[p["name"] for p in packages
                                        if not p["license"] and not p["licenseFile"]],
                issues=problems, review=review)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--target", help="Rust target triple, defaulting to the compiler host")
    parser.add_argument("--engine", choices=["native", "quickjs", "v8"], required=True)
    parser.add_argument("--renderer", choices=["software", "gles"], required=True)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if not binary.is_file() or binary.parent in args.out.resolve().parents:
        parser.error("Use a generated executable and a report outside its directory")
    target = args.target
    if not target:
        version = subprocess.check_output(["rustc", "-vV"], text=True)
        target = next(line.split()[1] for line in version.splitlines() if line.startswith("host:"))
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
        "--manifest-path", binary.parent / "Cargo.toml", "--filter-platform", target]))
    report = inspection(binary, args.renderer, args.engine, metadata, target,
                        dumpbin() if "windows" in target else None)
    args.out.parent.mkdir(exist_ok=True, parents=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(json.dumps(dict(packages=len(report["packages"]), imports=len(report["directImports"]),
                          issues=report["issues"], review=report["review"])))
    return int(bool(report["issues"]))


if __name__ == "__main__":
    sys.exit(main())
