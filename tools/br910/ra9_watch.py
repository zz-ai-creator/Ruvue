"""Exercise a self-contained 10k-node CSS watch fixture with the real host."""
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time

import psutil
from watch import read_events


def run(cli, output, width, repeats=5, painted=False, expect_local=False, layer=False):
    with tempfile.TemporaryDirectory(dir=output.parent) as folder:
        entry = Path(folder) / "App.rv"
        css = entry.with_name("style.css")
        nodes = "".join('<div class="{}"></div>'.format("cold" if i % 10 else "hot") for i in range(10000))
        if painted:
            nodes = f'<div class="sheet">{nodes}</div>'
        entry.write_text(f'<template width="{width}px" height="600px">{nodes}</template>\n'
                         '<script lang="rust">type State=i32;</script>\n<style src="./style.css"></style>',
                         encoding="utf8")

        effect = "body{opacity:0.9}" if layer else ".sheet{background-color:#345678}" if painted else ""
        fallback = painted or layer

        def save(key, n):
            css.write_text(effect + ".cold{width:4px;height:4px}.hot{width:8px;height:8px;--gap:2px;"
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
                    if expect_local or fallback:
                        patch = 75 if key == "minimum" else 103
                        expected = patch + (meta["full_bytes"] if fallback else 0)
                        if (meta["snapshot"] != fallback or meta["local"] == fallback
                                or meta["bytes"] != expected):
                            raise RuntimeError(batch)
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
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("width", type=int, nargs="?", default=800)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--painted", action="store_true", help="require exactly one fallback snapshot")
    mode.add_argument("--layer", action="store_true", help="require fallback for an oversized body with opacity")
    mode.add_argument("--local", action="store_true", help="require only a local style patch")
    args = parser.parse_args()
    result = args.output.resolve()
    result.parent.mkdir(exist_ok=True, parents=True)
    run(args.cli.resolve(), result, args.width, 1 if args.painted or args.layer else 5, args.painted, args.local, args.layer)
