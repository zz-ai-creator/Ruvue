"""Stage the native workspace solely for Cargo's non-uploading dry run."""
import argparse
from pathlib import Path
import shutil
import subprocess
from rehearse import ROOT, PACKAGES


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    stage = args.directory.resolve()
    if stage.is_relative_to(ROOT):
        parser.error("Use an independent directory")
    stage.mkdir(parents=True, exist_ok=False)
    for name in PACKAGES:
        relative = Path("apps/cli" if name == "ruvue-cli" else "crates/" + name)
        shutil.copytree(ROOT / relative, stage / relative,
                        ignore=shutil.ignore_patterns("target", ".git", "__pycache__"))
    for name in ("Cargo.lock", "LICENSE", "README.md"):
        shutil.copyfile(ROOT / name, stage / name)
    shutil.copyfile(ROOT / "Cargo.toml", stage / "Cargo.toml")
    # The staged workspace contains published crates only. Keep the exact
    # dependency requirement Cargo uses in the normalized facade package.
    facade = stage / "crates/ruvue/Cargo.toml"
    manifest = facade.read_text(encoding="utf8")
    snapshot = 'path = "../../vendor/ruvis/crates/ruvis", '
    if manifest.count(snapshot) != 1:
        raise ValueError("Unexpected renderer dependency in the facade")
    facade.write_text(manifest.replace(snapshot, ""), encoding="utf8")
    subprocess.run(["cargo", "generate-lockfile"], cwd=stage, check=True)
    subprocess.run(["cargo", "publish", "--workspace", "--dry-run", "--no-verify"],
                   cwd=stage, check=True)


if __name__ == "__main__":
    main()
