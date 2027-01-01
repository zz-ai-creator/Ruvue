import os
import pathlib
import runpy
import shutil
import subprocess as sp
import sys

here = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "br78"))
import lab

root = here.parents[1] / "target/br910"
sc = root / "sccache.exe"
profiles = {
    "A": (True, 2, False),
    "B": (False, 2, False),
    "C": (False, 2, True),
    "D": (False, 0, True),
    "E": (True, 0, False),
    "F": (False, 0, True),
}


def init():
    for name, rev in lab.pinned().items():
        lab.checkout(name, rev, root / name)
    lab.f = root / "Rufluent"
    runpy.run_path(str(here.parent / "br78/align.py"))
    code = (here.parent / "br06/meter.rs").read_text()
    code = code.replace(
        "let status=Command::new(&tool)",
        """let mut cmd=Command::new(&tool);
 if let Some(sc)=env::var_os("BR_SC") {
   if tool.to_string_lossy().ends_with("rustc.exe") {cmd=Command::new(sc);cmd.arg(&tool);}
 }
 let status=cmd""",
    )
    assert "let status=cmd" in code
    (root / "meter.rs").write_text(code)
    sp.run(["rustc", "meter.rs", "-o", "brlink.exe"], cwd=root, check=True)
    shutil.copy(root / "brlink.exe", root / "brwrap.exe")


def setup(p):
    inc, debug, cache = profiles[p]
    group = root / p
    lab.root = root
    lab.f = root / "Rufluent"
    lab.v = root / "Ruvue"
    lab.t = group / "build"
    lab.log = group / "calls.tsv"
    lab.env()
    os.environ.update(
        CARGO_PROFILE_DEV_DEBUG=str(debug),
        CARGO_PROFILE_DEV_INCREMENTAL=str(inc).lower(),
        CARGO_NET_OFFLINE="true",
        CARGO_TERM_COLOR="never",
    )
    os.environ.pop("CARGO_INCREMENTAL", None)
    os.environ.pop("BR_SC", None)
    if cache:
        os.environ.update(
            BR_SC=str(sc),
            SCCACHE_DIR=str(group / "cache"),
            SCCACHE_SERVER_PORT="44819",
            SCCACHE_CACHE_SIZE="10G",
            SCCACHE_IDLE_TIMEOUT="0",
        )
    return group


if __name__ == "__main__":
    init()
