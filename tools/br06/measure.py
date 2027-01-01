import json
import os
import re
import shutil
import subprocess as sp
import sys
import time
from pathlib import Path

from bench import LAB, build, group_release, write


def files(d):
    seen = set()
    table = {}
    for root, dirs, fs in os.walk(d):
        for f in fs:
            path = Path(root) / f
            st = path.stat()
            if st.st_ino not in seen:
                seen.add(st.st_ino)
                table[st.st_ino] = (st.st_mtime_ns, st.st_size)
    return table


def size(s):
    return sum(v[-1] for v in s.values())


def timed(d, tag):
    rows = (
        [l.split("\t") for l in (d / (tag + ".tsv")).read_text().splitlines()]
        if (d / (tag + ".tsv")).exists()
        else []
    )
    links = [float(t) for exe, k, t, ok in rows if exe.lower().endswith("link.exe")]
    crates = {
        k: float(t)
        for exe, k, t, ok in rows
        if Path(exe).stem.lower() == "rustc" and k != "other"
    }
    return {
        "ms": round(1000 * float((d / (tag + ".time")).read_text()), 3),
        "links": links,
        "rustc": crates,
    }


def binary(d):
    return d / "build" / ("release" if group_release(d.name) else "debug")


def deploy(d):
    dest = d / "deploy"
    dest.mkdir(exist_ok=True)
    base = binary(d)
    paths = [base / "br-app.exe", base / "icudtl.dat"]
    if d.name[0] in "CDE":
        paths.append(LAB / "native/br_skia.dll")
    if d.name[0] in "DE":
        paths += [base / "br_sdk.dll", base / "ruvis.dll"]
        if d.name[0] == "E":
            paths.append(base / "ruvue_runtime.dll")
        paths += list(
            Path(
                sp.check_output(["rustc", "--print", "target-libdir"]).decode().strip()
            ).glob("std-*.dll")
        )
    imports = {}
    for p in paths:
        shutil.copyfile(p, dest / p.name)
        if p.suffix != ".dat":
            data = sp.check_output(["dumpbin", "/dependents", p]).decode(
                errors="replace"
            )
            imports[p.name] = re.findall(
                r"^\s*([^\s]+\.dll)\s*$", data, re.IGNORECASE | re.MULTILINE
            )
    assert {p.name for p in paths} == {p.name for p in dest.iterdir()}
    return {"imports": imports, "bytes": {p.name: p.stat().st_size for p in paths}}


def run(d):
    dest = d / "deploy"
    env = {
        "SystemRoot": os.environ["SystemRoot"],
        "PATH": os.environ["SystemRoot"] + r"\System32",
    }
    t = time.perf_counter_ns()
    p = sp.run(
        [dest / "br-app.exe"],
        cwd=dest,
        env=env,
        check=False,
        capture_output=True,
        timeout=30,
    )
    if p.returncode:
        raise RuntimeError((d.name, hex(p.returncode), p.stderr[:200]))
    fields = [int(i) for i in p.stdout.split()]
    assert (
        fields[3:5] == [128, 3140154903525987087] and fields[6] == 3411346067373170688
    ), fields
    return (
        [(time.perf_counter_ns() - t) / 1e6]
        + [i / 1e6 for i in (fields[0], fields[1], fields[2], fields[5])]
        + [fields[3], fields[4], fields[6], fields[7]]
    )


def baseline(g):
    d = LAB / g
    info = deploy(d)
    print(g, run(d), flush=True)
    write(
        d / "base.json",
        json.dumps(
            {"info": info, "cold": timed(d, "cold"), "disk": size(files(d / "build"))}
        ),
    )


def edits(g):
    d = LAB / g
    if not (d / "base.json").exists():
        baseline(g)
    cases = {
        "app": ("probe/src/main.rs", "black_box(17)", "black_box({n})"),
        "runtime": (
            "crates/ruvue-runtime/src/surface/bitmap.rs",
            "let pixels = u64::from(width)",
            "let _ = std::hint::black_box({n}); let pixels = u64::from(width)",
        ),
        "ruvis": (
            "vendor/ruvis/crates/ruvis/src/ui/canvas.rs",
            "super::prepare_text_data()?;",
            "let _ = core::hint::black_box({n}); super::prepare_text_data()?;",
        ),
    }
    result = {}
    for kind in ["warm", *cases]:
        for i in range(3):
            tag = kind + str(i)
            before = files(d / "build")
            if kind != "warm":
                f, token, repl = cases[kind]
                p = d / "src" / f
                if not i:
                    source = p.read_text(encoding="utf8")
                assert token in source
                write(p, source.replace(token, repl.format(n=18 + i), 1))
            build(g, tag)
            after = files(d / "build")
            changed = sum(v[1] for k, v in after.items() if before.get(k) != v)
            result[tag] = dict(**timed(d, tag), changed=changed, disk=size(after))
            write(d / "edit.json", json.dumps(result))
    deploy(d)
    assert run(d)[-1] == 20


def runtime(groups):
    raw = {g: [] for g in groups}
    for i in range(12):
        for g in groups[i % len(groups) :] + groups[: i % len(groups)]:
            row = run(LAB / g)
            if i:
                raw[g].append(row)
    write(LAB / "runtime.json", json.dumps(raw))


if __name__ == "__main__":
    if sys.argv[1] == "run":
        runtime(sys.argv[2:])
    else:
        for g in sys.argv[2:]:
            {"base": baseline, "edit": edits}[sys.argv[1]](g)
