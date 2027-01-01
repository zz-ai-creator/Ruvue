"""Fresh BR06 run. Expects a Windows x64 MSVC environment and local pinned SDK."""

from audit import audit
from bench import HERE, LAB, build, init, setup, sp, sys
from measure import baseline, edits, runtime
from report import GROUPS, collect
from zero import check

if __name__ == "__main__":
    if any((LAB / g).exists() for g in GROUPS):
        raise SystemExit("Use a clean worktree for an independent run")
    init()
    audit()
    for group in GROUPS:
        setup(group)
        build(group, "cold")
        if group == "A6":
            sp.run([sys.executable, HERE / "native.py", group], check=True)
        baseline(group)
    for group in GROUPS:
        edits(group)
    runtime(GROUPS)
    for group in ["E6", "F6"]:
        check(group)
    collect()
