"""Measure save to the first Ruvis presentation for each acknowledged revision."""
import argparse
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import threading
import time

import psutil


def verify_compile(row, seq, kind):
    expected = ["style" if kind == "css" else "component"]
    local = kind == "css"
    size_ok = (0 < row["bytes"] < row["full_bytes"] if local
               else row["bytes"] == row["full_bytes"])
    if not (size_ok and row["local"] is local and row["snapshot"] is not local
            and row["accepted"] and row["sent"] and row["revision"] == seq
            and row["changes"]["causes"] == expected and row["bytes"] > 0):
        raise RuntimeError(f"Unexpected revision for {kind}: {row}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--nodes", type=int, default=1000)
    parser.add_argument("--rounds", type=int, default=10)
    args = parser.parse_args()
    if min(args.nodes, args.rounds) < 1:
        parser.error("Use positive node and round counts")
    folder = args.output.resolve()
    folder.mkdir(parents=True, exist_ok=False)
    source = folder / "App.rv"
    sheet = folder / "style.css"
    siblings = '<div class="cold"/>' * (args.nodes - 1)

    def write_view(number):
        source.write_text(f"""<template><window title="Ruvue watch measurement" width="480px" height="320px">
<div class="hot">Revision {number} {{{{ state }}}}</div>{siblings}</window></template>
<script lang="rust">type State=i32; fn init()->State{{0}}</script>
<style src="./style.css"></style>""", encoding="utf8")

    def write_css(number):
        color = "#334455" if number % 2 == 0 else "#554433"
        sheet.write_text(f".cold{{width:4px;height:4px}}.hot{{width:200px;height:48px;background-color:{color}}}",
                         encoding="utf8")

    write_view(0)
    write_css(0)
    env = dict(os.environ, RUVUE_WATCH_PRESENT="1", RUVUE_WATCH_AUDIT="1")
    events = queue.Queue()
    with (folder/"watch.log").open("wb") as log, (folder/"frames.jsonl").open("x") as frames:
        proc = psutil.Popen([args.cli.resolve(), "run", source, "--watch"], env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        receipts = queue.Queue()

        def drain():
            for line in proc.stderr:
                log.write(line)
                log.flush()
                found = re.fullmatch(rb"ruvue-present (\d+) (\d+) (\d+)", line.strip())
                if found:
                    events.put((*map(int, found.groups()), time.perf_counter_ns()))
                if line.startswith(b"ruvue-compile "):
                    info = json.loads(line.split(b" ", 1)[1])
                    if info.get("sent"):
                        receipts.put(info)
            events.put(None)

        def receive(timeout):
            row = events.get(timeout=timeout)
            if row is None:
                raise RuntimeError(f"Watch exited. Inspect {log.name}")
            return row

        thread = threading.Thread(target=drain, daemon=True)
        thread.start()
        try:
            pid, revision, _, _ = receive(600)
            host_process = psutil.Process(pid)
            if revision != 0:
                raise RuntimeError("Missing initial presentation")
            for i in range(args.rounds+1):
                for kind, writer in (("css", write_css), ("template", write_view)):
                    started = time.perf_counter_ns()
                    start = time.time_ns()
                    writer(i+1)
                    written = time.time_ns()
                    host, seq, end, received = receive(30)
                    info = receipts.get(timeout=30)
                    verify_compile(info, seq, kind)
                    if host != pid or seq != revision + 1 or end < written:
                        raise RuntimeError((pid, host, revision, seq, start, written, end))
                    elapsed = (received-started)/1e6
                    if abs(elapsed - (end-start)/1e6) > 20:
                        raise RuntimeError("Clock discontinuity or delayed presentation notification")
                    revision = seq
                    memory = host_process.memory_info()
                    row = dict(case=kind, warmup=i==0, pid=pid, revision=seq, nodes=args.nodes,
                               private=getattr(memory,"private",None), rss=memory.rss,
                               receipt_ms=elapsed, compile=info,
                               start_ns=start, written_ns=written, presented_ns=end,
                               save_ms=(end-start)/1e6, after_write_ms=(end-written)/1e6)
                    print(json.dumps(row), file=frames, flush=True)
        finally:
            children = proc.children(recursive=True) if proc.is_running() else []
            for child in reversed(children):
                try:
                    child.terminate()
                except psutil.NoSuchProcess:
                    pass
            if proc.is_running():
                proc.terminate()
            proc.wait(timeout=10)
            thread.join(timeout=5)


if __name__ == "__main__":
    main()
