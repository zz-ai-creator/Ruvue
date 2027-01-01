import json
import os
import pathlib
import shutil
import subprocess as sp

P = pathlib.Path
here = P(__file__).resolve().parent
root = here.parents[1] / "target/br78"
v = root / "Ruvue"
f = root / "Rufluent"
t = root / "build"
log = root / "calls.tsv"


def pinned():
    return {
        k: v["revision"]
        for k, v in json.loads((here / "graph.json").read_text()).items()
    }


def checkout(name, rev, dest):
    src = here.parents[2] / (name + "-br06")
    dest.mkdir()
    child = dict(os.environ, GIT_INDEX_FILE=str(dest.parent / (name + ".index")))
    sp.run(["git", "read-tree", rev], cwd=src, env=child, check=True)
    sp.run(
        ["git", "checkout-index", "--all", "--prefix=" + dest.as_posix() + "/"],
        cwd=src,
        env=child,
        check=True,
    )


def init():
    root.mkdir(parents=True)
    for name, rev in pinned().items():
        checkout(name, rev, root / name)
    sp.run(
        ["rustc", here.parent / "br06/meter.rs", "-o", root / "brlink.exe"],
        cwd=root,
        check=True,
    )
    shutil.copy(root / "brlink.exe", root / "brwrap.exe")


def env():
    os.environ.update(
        RUSTC_WRAPPER=str(root / "brwrap.exe"),
        BR_LINK=shutil.which("link.exe"),
        BR_LOG=str(log),
        CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=str(root / "brlink.exe"),
        CARGO_TARGET_DIR=str(t),
        RU_CACHE="off",
    )
    assert "MSVC" in os.environ["BR_LINK"]


if __name__ == "__main__":
    init()
    env()
    sp.run(
        ["cargo", "build", "--locked", "-p", "ruvue-cli", "-p", "ruvue"],
        cwd=v,
        check=True,
    )
