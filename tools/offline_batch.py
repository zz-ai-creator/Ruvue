"""Shared driver for the sealed, serial software Preview protocol."""
from hashlib import sha256
import json
import os
import subprocess as sp
import tempfile
import threading
import time


def encode(data):
    return json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode()


def digest(raw):
    return sha256(raw).hexdigest()


def require(condition, detail):
    if not condition:
        raise RuntimeError(str(detail)[:1000])


def run(cmd, data=None, timeout=30, env=None):
    start = time.perf_counter()
    child = sp.run(cmd, input=data, capture_output=True, timeout=timeout, env=env)
    require(not child.returncode, (cmd, child.stderr[-500:], child.stdout[:450]))
    return child.stdout, child.stderr, time.perf_counter() - start


def expected(exe, frame):
    raw, err, seconds = run([exe, encode(frame["options"]).decode()], encode(frame["view"]),
                            env=dict(os.environ, RUVUE_VIEW_STDIN="1"))
    value = json.loads(raw)
    if frame["options"].get("command") == "test":
        require(value.get("ok") is True and value.get("diagnostics") == [] and value.get("steps"), value)
    require(value.get("ok", True) and all(s["ok"] for s in value.get("steps", [])), value)
    return value, err, seconds


def sample(proc, generation):
    usage = proc.memory_info()
    ids = sorted(t.id for t in proc.threads())
    require(ids, "no thread sample")
    return dict(generation=generation, threads=len(ids), thread_ids=ids, rss=usage.rss,
                handles=proc.num_handles() if os.name == "nt" else proc.num_fds(),
                private=getattr(usage, "private", usage.rss))


def thread_growth(samples):
    # Idle Windows loader threads can retire after 30s. Keep the raw counts, but
    # never allow such a retirement to offset a newly observed worker.
    initial = set(samples[0]["thread_ids"])
    low = len(initial)
    growth = []
    for sample in samples:
        active = set(sample["thread_ids"])
        low = min(low, len(active))
        growth.append(max(len(active - initial), len(active) - low))
    return growth


def batch(exe, frames, oracle, sequence, traces, label, *, validate=None):
    import psutil  # Only live host sampling needs the desktop dependency.
    samples = []
    start = time.perf_counter()
    expected_err = bytearray()
    with tempfile.TemporaryFile() as err, sp.Popen([exe, "--offline-batch"], stdin=sp.PIPE,
                                                  stdout=sp.PIPE, stderr=err) as child:
        timed = label.startswith(("single-", "paired-"))
        proc = None if timed else psutil.Process(child.pid)
        watchdog = threading.Timer(max(45, len(sequence) * 0.5), child.kill)
        watchdog.start()
        try:
            for n, idx in enumerate(sequence, 1):
                before = time.perf_counter()
                frame = frames[idx]
                child.stdin.write(encode(dict(frame, generation=n)) + b"\n")
                child.stdin.flush()
                line = child.stdout.readline()
                if not line:
                    err.seek(0)
                    raise RuntimeError((label, n, idx, err.read()[-900:]))
                try:
                    row = json.loads(line)
                except ValueError as error:
                    raise RuntimeError(f"Unexpected stdout from case {idx}: {line[:160]!r}") from error
                require(row["closed"] and row["generation"] == n and row["pid"] == child.pid
                        and row["engine"] == frame["view"]["engine"], row)
                stats = row["resources"]
                vm = int(row["engine"] != "native")
                require(stats["vm_created"] == stats["vm_dropped"] == vm, (idx, stats))
                if oracle is not None:
                    require(row["result"] == oracle[idx][0], (idx, row["result"], oracle[idx][0]))
                    expected_err.extend(oracle[idx][1])
                if validate is not None:
                    validate(idx, row["result"])
                require(oracle is not None or validate is not None, "Missing scenario checks")
                row.update(case=idx, order=label, seconds=time.perf_counter() - before)
                traces.write(encode(row) + b"\n")
                if proc is not None and (n % 100 == 0 or n == len(sequence)):
                    samples.append(sample(proc, n))
                    require(not proc.children(), "unexpected child of preview")
            child.stdin.close()
            require(child.wait(timeout=10) == 0 and not child.stdout.read(), "extra output or failure")
            err.seek(0)
            require(err.read() == expected_err, "stderr mismatch")
        finally:
            watchdog.cancel()
            if child.poll() is None:
                child.kill()
    return dict(label=label, pid=child.pid, count=len(sequence),
                seconds=time.perf_counter() - start, samples=samples)
