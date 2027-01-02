"""Exercise a self-contained 10k-node CSS watch fixture with the real host."""
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading
import time

import psutil
from watch import read_events


def run(cli, output, width, repeats=5):
    with tempfile.TemporaryDirectory(dir=output.parent) as folder:
        entry = Path(folder) / "App.rv"
        css = entry.with_name("style.css")
        nodes = "".join('<div class="{}"></div>'.format("cold" if i % 10 else "hot") for i in range(10000))
        entry.write_text(f'<template width="{width}px" height="600px">{nodes}</template>\n'
                         '<script lang="rust">type State=i32;</script>\n<style src="./style.css"></style>',
                         encoding="utf8")

        def save(key, n):
            css.write_text(".cold{width:4px;height:4px}.hot{width:8px;height:8px;--gap:2px;"
                           f"min-width:{n if key == 'minimum' else 5}px;"
                           f"padding:{n if key == 'padding' else 5}px var(--gap)}}", encoding="utf8")

        save("minimum", 5)
        env = dict(os.environ, RUVUE_WATCH_PRESENT="1", RUVUE_WATCH_AUDIT="1")
        events = queue.Queue()
        proc = psutil.Popen([cli, "run", entry, "--watch"], env=env,
                            stderr=subprocess.PIPE, stdout=subprocess.DEVNULL)
        try:
            threading.Thread(target=read_events, args=(proc.stderr, events), daemon=True).start()
            rows = []
            pid = None
            for rev in range(1 + 4 * repeats):
                key = "minimum" if rev <= 2 * repeats else "padding"
                start = time.time_ns()
                if rev:
                    save(key, 6 if rev % 2 else 5)
                batch = {}
                while len(batch) < 2:
                    kind, info = events.get(timeout=300 if not rev else 30)
                    if kind not in ("present", "compile") or kind in batch:
                        raise RuntimeError((rev, kind, info))
                    batch[kind] = info
                current, shown, end = batch["present"]
                _, meta = batch["compile"]
                if pid is None:
                    pid = current
                if (shown != rev or current != pid or not meta["accepted"] or
                        meta["revision"] != rev or bool(meta["sent"]) != bool(rev)):
                    raise RuntimeError(batch)
                if rev:
                    row = dict(width=width, key=key, restore=not rev % 2, elapsed_us=(end-start)//1000,
                               cli_rss=proc.memory_info().rss, host_rss=psutil.Process(pid).memory_info().rss,
                               **meta)
                    rows.append(row)
                    output.write_text(json.dumps(rows, indent=1), encoding="utf8")
                    print(key, rev, row["elapsed_us"], meta["local"], flush=True)
        finally:
            children = proc.children(recursive=True)
            for child in children:
                try:
                    child.terminate()
                except psutil.NoSuchProcess:
                    pass
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=15)
            psutil.wait_procs(children, timeout=10)


if __name__ == "__main__":
    result = Path(sys.argv[2]).resolve()
    result.parent.mkdir(exist_ok=True, parents=True)
    run(Path(sys.argv[1]).resolve(), result, int(sys.argv[3]) if len(sys.argv)>3 else 800)
