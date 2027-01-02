"""Measure Buttons saves in a disposable, already built BR daily workspace.

Run from a Visual Studio developer shell with psutil installed. The argument
is the *copy*, never a working tree. Each invocation prints NDJSON to stdout.
"""
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import sys
import threading
import time

import psutil

from config import lab
from daily import configure


def cases(root):
    kit = root / "crates/rufluent/src"
    app = root / "examples/buttons/src/App.rv"
    button = kit / "RButton.rv"
    yield "page-css", app, b"gap: 12px;", b"gap: 14px;"
    yield "component-css", kit / "button.css", b"min-width: 96px;", b"min-width: 99px;"
    yield "page-text", app, b">A1</RButton>", b">Alpha</RButton>"
    wrapper = b"<span class='caption'>" if os.getenv("BR_WATCH_CLASS") else b"<span>"
    yield "component-tree", button, b"<slot/></span>", wrapper + b"<slot/></span></span>"
    field = b"    aria_label: Option<String>,"
    yield "prop", button, field, field + b"\n    audit_hint: Option<String>,"


def read_events(stream, events):
    try:
        for line in stream:
            hit = re.fullmatch(rb"ruvue-present (\d+) (\d+) (\d+)", line.strip())
            if hit:
                events.put(("present", tuple(map(int, hit.groups()))))
            elif line.startswith(b"watch span_count="):
                events.put(("spans", tuple(map(int, line.strip().split(b"=")[1].split()))))
                sys.stderr.buffer.write(line)
            elif line.startswith(b"watch run_hash="):
                events.put(("mounted", line.strip().split(b"=")[1]))
                sys.stderr.buffer.write(line)
            elif line.startswith(b"ruvue-compile "):
                events.put(("compile", (time.time_ns(), json.loads(line.split(b" ", 1)[1]))))
            else:
                sys.stderr.buffer.write(line)
    finally:
        events.put(("exit", None))


def measure(root):
    configure(root)
    if (lab.f / ".git").exists() or lab.f.resolve() != lab.f or not (root / "brwrap.exe").is_file():
        raise ValueError("Expected an isolated BR daily copy")
    edits = list(cases(lab.f))
    for _, path, before, _ in edits:
        if (not path.resolve().is_relative_to(lab.f) or path.stat().st_nlink > 1
                or path.read_bytes().count(before) != 1):
            raise ValueError(f"Fixture changed: {path}")
    os.environ.update(RUVUE_WATCH_PRESENT="1", RUVUE_WATCH_AUDIT="1",
                      RUVUE_CACHE_DIR=os.environ["RUVUE_CACHE_DIR"] if os.getenv("RU_ACCEPT_SLOT") else str(root / "watch-cache"))
    offset = lab.log.stat().st_size

    def report(**row):
        nonlocal offset
        with lab.log.open("rb") as meter:
            meter.seek(offset)
            calls = []
            for line in meter:
                tool, name, _, _ = line.decode().split("\t")
                if tool.endswith("link.exe"):
                    calls.append("link")
                elif name not in ("other", "___"):
                    calls.append(name)
            offset = meter.tell()
        print(json.dumps(dict(row, calls=calls)), flush=True)
        if "action" in row and calls:
            raise RuntimeError("Unexpected build during watch save")

    events = queue.Queue()
    start = time.time_ns()
    proc = psutil.Popen(
        [lab.t / "debug/ruvue.exe", "run", "-p", "rufluent-buttons", "--watch",
         "--ruvis-path", lab.v / "vendor/ruvis/crates/ruvis"],
        cwd=lab.f, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL,
    )
    try:
        threading.Thread(target=read_events, args=(proc.stderr, events), daemon=True).start()
        initial = {}
        for _ in range(2):
            kind, event = events.get(timeout=480)
            if kind == "exit" or kind in initial:
                raise RuntimeError(f"Unexpected startup event {kind}")
            initial[kind] = event
        first = initial["present"]
        scanned, scan = initial["compile"]
        if first[1] != 0 or scan["sent"] or scan["revision"] or not scan["accepted"]:
            raise RuntimeError("Unexpected initial scan or presentation")
        report(key="start", pid=first[0], ms=(first[2] - start) / 1e6)
        report(key="scan", info=scan, ms=scan["scan_us"] / 1000,
               ready_ms=(max(scanned, first[2]) - start) / 1e6)
        revision = 0
        for key, path, before, after in edits:
            original = path.read_bytes()
            changed = original.replace(before, after)
            try:
                for action, data in (("edit", changed), ("restore", original)):
                    time.sleep(0.25)
                    expected = original if action == "edit" else changed
                    if not events.empty() or path.read_bytes() != expected:
                        raise RuntimeError("Concurrent edit or unpaired event")
                    start = time.time_ns()
                    path.write_bytes(data)
                    info = end = mounted = spans = None
                    while info is None or (info.get("sent") and end is None):
                        kind, event = events.get(timeout=45)
                        if kind == "present" and event[:2] == (first[0], revision + 1):
                            end = event[2]
                        elif kind == "mounted" and key == "page-text" and mounted is None:
                            mounted = event
                        elif kind == "spans" and key == "component-tree" and spans is None:
                            spans = event
                        elif kind == "compile" and info is None:
                            received, info = event
                        else:
                            raise RuntimeError(f"Unexpected event {kind}")
                    if key == "prop":
                        if (end or info.get("sent")
                                or (action == "edit" and info.get("failed") != "restart")
                                or (action == "restore" and (not info["accepted"]
                                                            or info["revision"] != revision))):
                            raise RuntimeError("Declaration restart contract changed")
                    else:
                        revision += 1
                        if not end or not info["accepted"] or info["revision"] != revision:
                            raise RuntimeError("Missing corresponding presented frame")
                    if key == "page-text":
                        # FNV-1a of the mounted inline sections, Alpha then A1.
                        want = b"4fda04cbc245e18b" if action == "edit" else b"09089307b5a13d87"
                        if mounted != want or not info["local"]:
                            raise RuntimeError("Inline text was not updated in place")
                    # FNV-1a of the committed span class for this revision.
                    class_hash = 0x5daa28eb864c02a5 if os.getenv("BR_WATCH_CLASS") and action == "edit" else 0xcbf29ce484222325
                    if key == "component-tree" and (spans != (int(action == "edit"), class_hash) or not info["local"]):
                        raise RuntimeError(f"unexpected mounted span count {spans} on {action}")
                    if key == "component-tree" and os.getenv("BR_WATCH_CLASS"):
                        lower = info["lower"]
                        if not lower["reused_matches"] or lower["css_warnings"] != (action == "edit"):
                            raise RuntimeError("Lost clean analysis or suppressed inline diagnostics")
                    report(key=key, action=action, info=info,
                           present_ms=(end - start) / 1e6 if end else None,
                           receipt_ms=(received - start) / 1e6)
            finally:
                if path.read_bytes() == changed:
                    path.write_bytes(original)
    finally:
        if proc.is_running():
            for child in reversed(proc.children(recursive=True)):
                try:
                    child.terminate()
                except psutil.NoSuchProcess:
                    pass
            proc.terminate()
            proc.wait(timeout=15)


if __name__ == "__main__":
    measure(Path(sys.argv[1]).resolve())
