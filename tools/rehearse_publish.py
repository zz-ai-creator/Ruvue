"""Stage the two development workspaces together solely for Cargo's non-uploading dry run."""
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
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf8")
    manifest = manifest.replace('exclude = ["crates/ruvue-v8", "target"]', 'exclude = ["target"]')
    manifest = manifest.replace('members = [\n', 'members = [\n    "crates/ruvue-v8",\n', 1)
    (stage / "Cargo.toml").write_text(manifest, encoding="utf8")
    v8 = stage / "crates/ruvue-v8/Cargo.toml"
    text = v8.read_text(encoding="utf8")
    v8.write_text(text[text.index("[package]"):].replace("[profile.dev]\ndebug = 0\n", ""),
                  encoding="utf8")
    subprocess.run(["cargo", "publish", "--workspace", "--dry-run", "--no-verify"],
                   cwd=stage, check=True)


if __name__ == "__main__":
    main()
