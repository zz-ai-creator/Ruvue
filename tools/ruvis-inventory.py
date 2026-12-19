"""Inventory public declarations of the locked Ruvis UI source, without compiling it."""
import re
import subprocess
import sys
from pathlib import Path

root = Path(sys.argv[1])
rev = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()
if "#" + rev not in Path("Cargo.lock").read_text(encoding="utf8"):
    raise SystemExit("Use the Ruvis commit in Cargo.lock")
src = root / "crates/ruvis/src"
print("# Ruvis UI declaration index", rev, "\n")
print("Source inventory including conditional declarations. Names alone do not prove availability.\n")
for path in [src / "ui.rs", *sorted((src / "ui").rglob("*.rs"))]:
    names = re.findall(r"^\s*pub\s+(?:(?:unsafe|async|const)\s+)*(?:fn|struct|enum|trait|type|const|static)\s+(\w+)", path.read_text(encoding="utf8"), re.M)
    if names:
        print("##", path.relative_to(src).as_posix(), "\n")
        print(", ".join(sorted(set(names))), "\n")
