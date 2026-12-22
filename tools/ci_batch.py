"""Combine reviewed PR heads without changing the caller's checkout or updating main."""
import argparse
import re
import subprocess
from pathlib import Path


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, text=True, encoding="utf8").strip()


def prepare(root, base, entries, publish=False):
    if not re.fullmatch("[0-9a-f]{40}", base) or not entries:
        raise ValueError("Supply the reviewed main SHA and at least one PR")
    refs = {"refs/heads/main": base}
    for item in entries:
        match = re.fullmatch(r"([1-9][0-9]*)@([0-9a-f]{40})", item)
        if not match:
            raise ValueError("Expected PR_NUMBER@40_HEX_SHA")
        ref = f"refs/pull/{match[1]}/head"
        if ref in refs:
            raise ValueError("Duplicate PR")
        refs[ref] = match[2]

    def current():
        rows = git(root, "ls-remote", "--refs", "origin", *refs)
        if {name: sha for sha, name in (row.split() for row in rows.splitlines())} != refs:
            raise ValueError("Base or PR has changed. Review the new revisions before combining.")

    current()
    git(root, "fetch", "--no-tags", "--no-write-fetch-head", "origin", *refs)
    head = base
    for name, sha in list(refs.items())[1:]:
        if git(root, "merge-base", head, sha) == sha:
            raise ValueError(f"Already integrated {name}")
        try:
            tree = git(root, "merge-tree", "--write-tree", head, sha)
        except subprocess.CalledProcessError as exc:
            raise ValueError(f"Resolve conflicts in {name} and review again\n{exc.output}") from exc
        head = git(root, "commit-tree", tree, "-p", head, "-p", sha, "-m", f"Integrate {name} at {sha}")
    branch = f"codex/integration-{head[:16]}"
    if publish:
        current()
        git(root, "push", "origin", f"{head}:refs/heads/{branch}")
    return head, branch


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--publish", action="store_true", help="Push a new candidate branch to origin")
    parser.add_argument("entries", nargs="+", metavar="NUMBER@SHA")
    args = parser.parse_args()
    try:
        revision, branch = prepare(Path(__file__).resolve().parents[1], args.base, args.entries, args.publish)
    except (ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    print(revision, branch, "published" if args.publish else "preview only")
