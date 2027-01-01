"""One public-surface edit per layer, with the local integration test and consumer targets."""

import json
import sys
import time

from lab import env, f, log, root, sp, v
from prep import cmd, prepare
from series import cases, snapshot, totals

u = root / "Ruvis"
suites = {
    "vis": (u, "-p ruvis --features desktop --test canvas"),
    "rt": (v, "-p ruvue-runtime --test behavior"),
    "html": (v, "-p ruvue-backend-ruvis --test binary"),
    "core": (f, "-p rufluent --test branding"),
    "button": (f, "-p rufluent --test branding"),
}


def measure(key, label):
    pre = snapshot()
    pos = log.stat().st_size
    cwd, args = suites[key]
    phases = {}

    def phase(name, callback):
        start = time.perf_counter()
        callback()
        phases[name] = round(1000 * (time.perf_counter() - start), 2)

    if key in ["html", "button"]:
        if key == "html":
            phase(
                "cli",
                lambda: sp.run(
                    ["cargo", "build", "--locked", "-p", "ruvue-cli"], cwd=v, check=True
                ),
            )
        phase("prepare", prepare)
    phase(
        "test_build",
        lambda: sp.run(
            ("cargo test --locked --no-run " + args).split(), cwd=cwd, check=True
        ),
    )
    phase("app", lambda: sp.run(cmd, cwd=f, check=True))
    after = snapshot()
    changed = {k: x for k, x in after.items() if pre.get(k) != x}
    calls = []
    for line in log.read_bytes()[pos:].decode().splitlines():
        tool, name, ms, ok = line.split("\t")
        if label == "prime" and name == "other" and tool.endswith("rustc.exe"):
            continue
        assert ok == "true"
        if name != "___":
            calls.append(["link" if tool.endswith("link.exe") else name, float(ms)])
    row = {
        "key": key,
        "n": label,
        "ms": phases,
        "calls": calls,
        "before": totals(pre),
        "after": totals(after),
        "changed": totals(changed),
        "count": len(changed),
    }
    with (root / "surface.jsonl").open("a") as out:
        print(json.dumps(row), file=out)
    print(key, label, phases, flush=True)


def probe(key):
    p = cases[key][0]
    paths = [p]
    if key == "vis":
        paths.append(u / "crates/ruvis/src/ui/canvas.rs")
    if key == "html":
        paths = [v / "crates/ruvue-backend-ruvis/src/lib.rs"]
    if key in ["rt", "core"]:
        paths = [p.with_name("lib.rs")]
    data = {path: path.read_bytes() for path in paths}
    measure(key, "prime")
    measure(key, "clean")
    try:
        for path, before in data.items():
            if key == "button":
                assert before.count(b"struct Props {") == 1
                after = before.replace(
                    b"struct Props {",
                    b"struct Props {\n    probe_label: Option<String>,",
                )
            else:
                after = (
                    before
                    + b"\n/// Isolated public signature probe.\npub fn br_public_probe(_: u32) -> bool { true }\n"
                )
            path.write_bytes(after)
        measure(key, "api")
    finally:
        for path, before in data.items():
            path.write_bytes(before)
    measure(key, "restore")


if __name__ == "__main__":
    env()
    for key in sys.argv[1:] or suites:
        probe(key)
