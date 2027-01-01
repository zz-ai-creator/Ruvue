"""Snapshot only repository inputs into a fresh sibling, outside Cargo's config search path."""

import os
import pathlib
import shutil
import subprocess as sp

import lab


def workspace():
    source = pathlib.Path(__file__).resolve().parents[3]
    root = pathlib.Path(os.environ["BR_DAILY_ROOT"]).resolve()
    if root.parent != source or root.name in {"Ruvue", "Ruvis", "Rufluent"}:
        raise ValueError("Use a new sibling of the three checkouts")
    root.mkdir()
    for repo in ("Ruvis", "Ruvue", "Rufluent"):
        src = source / repo
        for filename in (
            sp.check_output(
                ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                cwd=src,
            )
            .decode()
            .split("\0")
        ):
            if not filename:
                continue
            dest = root / repo / filename
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src / filename, dest)
        if not (root / repo / ".cargo/config.toml").is_file():
            raise ValueError(repo)
    sp.run(
        ["rustc", source / "Ruvue/tools/br06/meter.rs", "-o", root / "brlink.exe"],
        cwd=root,
        check=True,
    )
    shutil.copy(root / "brlink.exe", root / "brwrap.exe")
    return root, configure(root)


def configure(root):
    group = root / "daily"
    lab.root = root
    lab.f = root / "Rufluent"
    lab.v = root / "Ruvue"
    lab.t = group / "build"
    lab.log = group / "calls.tsv"
    lab.env()
    os.environ["CARGO_NET_OFFLINE"] = "true"
    for name in os.environ:
        if name.startswith("CARGO_PROFILE_") or name in (
            "CARGO_INCREMENTAL",
            "CARGO_BUILD_BUILD_DIR",
        ):
            raise ValueError("Unset profile overrides for this experiment: " + name)
    return group
