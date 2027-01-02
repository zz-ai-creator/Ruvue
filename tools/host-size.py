"""Build seven matched Windows Release hosts from two generated Counter manifests."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib


def run(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True, encoding="utf8").strip()


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("ui", "desktop", "renderer", "out"):
        parser.add_argument("--" + arg, required=True, type=Path)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    target = "x86_64-pc-windows-msvc"
    build = (args.target_dir or Path(os.environ.get("RU_ACCEPT_TARGET", out / "build"))).resolve()
    renderer = args.renderer.resolve()
    version = run("git", "rev-parse", "HEAD", cwd=renderer)
    if run("git", "status", "--porcelain", "--untracked-files=no", cwd=renderer):
        raise RuntimeError("Expected a clean Ruvis checkout")
    report = {"ruvis": version, "target": target, "rustc": run("rustc", "-vV"), "groups": {}}
    for kind, features in (("ui", ["ui-core", "svg", "png"]),
                           ("desktop", ["window", "svg", "png", "clipboard-files", "accessibility"])):
        src = getattr(args, kind).resolve()
        cargo = (src / "Cargo.toml").read_text(encoding="utf8")
        manifest = tomllib.loads(cargo)
        dep = manifest["dependencies"]["ruvis"]
        if not Path(dep["path"]).samefile(renderer / "crates/ruvis"):
            raise RuntimeError("Generated host must point at the pinned renderer")
        if set(dep["features"]) != set(features) or dep.get("default-features", True):
            raise RuntimeError("Generate the two lean profiles first")
        key = "features=" + json.dumps(dep["features"], separators=(",", ":"))
        assert cargo.count(key) == 1
        variants = {"full": [kind], "lean": features}
        for f in ("png", "accessibility"):
            if f in features:
                variants["no-" + f] = [v for v in features if v != f]
        for label, selected in variants.items():
            name = kind + "-" + label
            dest = out / name
            dest.mkdir()
            (dest / "Cargo.toml").write_text(cargo.replace(key, "features=" + json.dumps(selected)), encoding="utf8")
            for file in ("main.rs", "Cargo.lock"):
                shutil.copyfile(src / file, dest / file)
            if kind == "desktop":
                shutil.copyfile(src / "app.rvui", dest / "app.rvui")
            command = ["cargo", "build", "--release", "--target", target, "--target-dir", str(build)]
            with (dest / "build.log").open("wb") as log:
                subprocess.run(command, cwd=dest, stdout=log, stderr=subprocess.STDOUT, check=True)
            tree = run("cargo", "tree", "--locked", "--target", target, "-e", "features", cwd=dest)
            (dest / "features.txt").write_text(tree, encoding="utf8")
            if run("git", "rev-parse", "HEAD", cwd=renderer) != version or run(
                    "git", "status", "--porcelain", "--untracked-files=no", cwd=renderer):
                raise RuntimeError("Ruvis changed during measurement")
            exe = dest / "app.exe"
            shutil.copyfile(build / target / "release" / (manifest["package"]["name"] + ".exe"), exe)
            view = dest / "app.rvui"
            row = dict(features=selected, exe=exe.stat().st_size, sha256=sha(exe),
                       source=sha(dest / "main.rs"), view=view.stat().st_size if view.exists() else 0)
            report["groups"][name] = row
            (out / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")
            print(name, row["exe"], flush=True)


if __name__ == "__main__":
    main()
