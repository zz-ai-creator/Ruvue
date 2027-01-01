import collections
import json
import os
import sys
import time

from capture import capture
from lab import env, f, log, root, sp, t, v
from prep import cmd, prepare

cases = {
    "vis": (
        v / "vendor/ruvis/crates/ruvis/src/ui/canvas.rs",
        "pub fn new(width: u32, height: u32) -> Result<Self, Error> {",
    ),
    "rt": (
        v / "crates/ruvue-runtime/src/worker.rs",
        "pub fn submit(&mut self) -> Result<()> {",
    ),
    "html": (
        v / "crates/ruvue-backend-ruvis/src/style.rs",
        '"button" => {\n                // A button with no author display still has a normal text line.',
    ),
    "core": (
        f / "crates/rufluent/src/color.rs",
        "pub fn hsv_rgb(hue: f64, saturation: f64, value: f64) -> String {",
    ),
    "button": (
        f / "crates/rufluent/src/RButton.rv",
        "fn effective_size(props: &Props, ctx: &Inject) -> String {",
    ),
    "css": (f / "crates/rufluent/src/button.css", "min-width: 96px;"),
    "template": (f / "crates/rufluent/src/RButton.rv", "<button :disabled="),
}


def snapshot():
    out = {}
    for base in [
        t,
        f / "crates/rufluent/ruvue-generated",
        f / "examples/buttons/target",
        f / "examples/badges/target",
    ]:
        for d, _, files in os.walk(base):
            for file in files:
                path = os.path.join(d, file)
                st = os.stat(path)
                assert st.st_ino
                kind = (
                    "inc"
                    if "\\incremental\\" in path
                    else "generated"
                    if base != t
                    else os.path.splitext(file)[1] or "other"
                )
                out[st.st_ino] = (st.st_size, st.st_mtime_ns, kind)
    return out


def totals(s):
    c = collections.Counter()
    for size, _, kind in s.values():
        c[kind] += size
    return dict(c.most_common(15)), sum(x[0] for x in s.values())


def run(key, n, pre):
    start = log.stat().st_size
    phases = {}
    for label, func in [
        (
            "cli",
            lambda: sp.run(
                ["cargo", "build", "--locked", "-p", "ruvue-cli"], cwd=v, check=True
            ),
        ),
        ("prepare", prepare),
        ("app", lambda: sp.run(cmd, cwd=f, check=True)),
    ]:
        if label == "cli" and key not in ("rt", "html", "warm"):
            continue
        if label == "prepare" and key not in (
            "html",
            "button",
            "css",
            "template",
            "text",
            "warm",
        ):
            continue
        a = time.perf_counter()
        func()
        phases[label] = round(1000 * (time.perf_counter() - a), 2)
    raw = log.read_bytes()[start:].decode().splitlines()
    events = []
    for line in raw:
        tool, name, ms, ok = line.split("\t")
        assert ok == "true"
        if name != "___":
            events.append(["link" if tool.endswith("link.exe") else name, float(ms)])
    after = snapshot()
    changed = {k: x for k, x in after.items() if pre.get(k) != x}
    row = {
        "key": key,
        "n": n,
        "ms": phases,
        "calls": events,
        "before": totals(pre),
        "after": totals(after),
        "changed": totals(changed),
        "count": len(changed),
    }
    with (root / "samples.jsonl").open("a") as stream:
        print(json.dumps(row), file=stream)
    print(
        key, n, phases, len(events), round(totals(changed)[1] / 1048576, 1), flush=True
    )
    if key in ("button", "html", "rt", "css", "template") and n >= 2:
        with (root / "files.jsonl").open("a") as stream:
            print(json.dumps([[key, n], capture()]), file=stream)
    return after


if __name__ == "__main__":
    env()
    s = snapshot()
    for key in sys.argv[1:]:
        if key == "warm":
            s = run(key, 0, s)
            continue
        path, needle = cases[key]
        data = path.read_bytes()
        old = needle.encode().replace(b"\n", b"\r\n" if b"\r\n" in data else b"\n")
        assert data.count(old) == 1, key
        try:
            for i in range(1, 4 if key in ("css", "template") else 21):
                new = (
                    old
                    + b"\n    let _ = std::hint::black_box("
                    + str(100 + i).encode()
                    + b"u32);"
                )
                if key == "css":
                    new = f"min-width: {96 + i}px;".encode()
                if key == "template":
                    new = f'<button title="probe{i}" :disabled='.encode()
                path.write_bytes(data.replace(old, new))
                s = run(key, i, s)
        finally:
            path.write_bytes(data)
        s = run(key, -1, s)
