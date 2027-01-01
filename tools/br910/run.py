import json
import os
import subprocess as sp
import sys
import time

from config import lab, profiles, root, sc, setup

p = sys.argv[1]
daily = p == "daily"
if daily:
    from daily import workspace

    root, group = workspace()
    cache = False
else:
    group = setup(p)
    cache = profiles[p][2]

from capture import capture
from prep import cmd, prepare
from series import cases, snapshot, totals
from variants import variants

cli = ["cargo", "build", "--locked", "-p", "ruvue-cli"]


def cargo(args, cwd):
    if daily:
        if args == cli:
            args = ["cargo", "ui-dev"]
        elif args == cmd:
            args = ["cargo", "ui-dev", *cmd[3:]]
    if p == "F":
        hot = {
            "Ruvis": ["ruvis"],
            "Ruvue": ["ruvue-backend-ruvis"],
            "Rufluent": ["ruvis", "ruvue-runtime", "rufluent"],
        }[cwd.name]
        args = list(args)
        for name in hot:
            args.extend(["--config", f"profile.dev.package.{name}.incremental=true"])
    sp.run(args, cwd=cwd, check=True)


def stats():
    if not cache:
        return {}
    data = json.loads(sp.check_output([sc, "--show-stats", "--stats-format", "json"]))[
        "stats"
    ]
    return {
        k: sum(data[k]["counts"].values())
        for k in ["cache_hits", "cache_misses", "cache_errors"]
    } | {
        k: data[k]
        for k in [
            "compile_requests",
            "cache_writes",
            "cache_write_errors",
            "requests_not_cacheable",
            "non_cacheable_compilations",
        ]
    }


def disk():
    files = snapshot()
    extras = {}
    for folder, _, names in os.walk(group / "cache"):
        for name in names:
            st = os.stat(os.path.join(folder, name))
            extras[st.st_ino] = st.st_size
    return files, sum(extras.values())


def record(key, action, steps):
    before, old = disk()
    pos = lab.log.stat().st_size if lab.log.exists() else 0
    start = stats()
    phases = {}
    for label, fn in steps:
        s = time.perf_counter()
        fn()
        phases[label] = round((time.perf_counter() - s) * 1000, 2)
    end = stats()
    delta = {k: end[k] - start[k] for k in start}
    calls = []
    for row in lab.log.read_bytes()[pos:].decode().splitlines():
        tool, name, ms, ok = row.split("\t")
        if tool.endswith("link.exe"):
            name = "link"
        elif name in ("___", "other"):
            continue
        assert ok == "true", row
        calls.append([name, float(ms)])
    after, size = disk()
    changed = {k: x for k, x in after.items() if before.get(k) != x}
    meta = {
        "profile": p,
        "key": key,
        "action": action,
        "ms": phases,
        "cache": delta,
        "calls": calls,
        "before": totals(before),
        "after": totals(after),
        "changed": totals(changed),
        "cache_bytes": size,
        "cache_before": old,
    }
    if key in ("clean", "html", "button"):
        meta["hashes"] = capture()
    with (group / "samples.jsonl").open("a") as stream:
        print(json.dumps(meta), file=stream)
    print(p, key, action, phases, delta, flush=True)
    if key == "clean":
        assert not calls, calls


def steps(key):
    out = []
    if key in ("rt", "html", "prime", "clean", "unified"):
        out.append(("cli", lambda: cargo(cli, lab.v)))
    if key in ("button", "html", "prime"):
        out.append(("prepare", prepare))
    out.append(("app", lambda: cargo(cmd, lab.f)))
    return out


def trial(key):
    path, needle = cases[key]
    data = path.read_bytes()
    old = needle.encode().replace(b"\n", b"\r\n" if b"\r\n" in data else b"\n")
    assert data.count(old) == 1
    try:
        path.write_bytes(
            data.replace(old, old + b"\n    let _ = std::hint::black_box(101u32);")
        )
        record(key, "edit", steps(key))
    finally:
        path.write_bytes(data)
    record(key, "restore", steps(key))


def run():
    if p != "A":
        record("prime", "cold", steps("prime"))
    record("clean", "check", steps("clean"))
    for key in ("vis", "core", "rt", "html", "button"):
        trial(key)
    if daily:
        record("unified", "check", steps("unified"))
        record(
            "standalone",
            "desktop",
            [("desktop", lambda: cargo(["cargo", "ui-dev"], root / "Ruvis"))],
        )
        return
    record(
        "unified",
        "check",
        [
            ("cli", lambda: cargo(cli, lab.v)),
            ("app", lambda: cargo(cmd + ["-p", "ruvue"], lab.f)),
        ],
    )
    (group / "base.json").write_text(json.dumps(variants()))
    record("mixed", "expand", [("both", lambda: cargo(cli + ["-p", "ruvue"], lab.v))])
    record("return", "check", steps("unified"))
    (group / "mixed.json").write_text(json.dumps(variants()))
    record(
        "standalone",
        "test",
        [
            (
                "canvas",
                lambda: cargo(
                    [
                        "cargo",
                        "test",
                        "--locked",
                        "--no-run",
                        "-p",
                        "ruvis",
                        "--features",
                        "desktop",
                        "--test",
                        "canvas",
                    ],
                    root / "Ruvis",
                ),
            )
        ],
    )


if __name__ == "__main__":
    if p != "A":
        group.mkdir()
    assert not (group / "samples.jsonl").exists()
    if cache:
        sp.run([sc, "--start-server"], check=True)
    try:
        run()
    finally:
        if cache:
            sp.run([sc, "--stop-server"], check=True)
